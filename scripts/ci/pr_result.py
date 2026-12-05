#!/usr/bin/env python3
"""The result of the checks of a pull request, and how long each job took (agency#1823, pr.yml).

    pr_result.py verdict     reads $NEEDS (the `needs` context of the `pr-result` job as JSON), $BASE_REF (the branch the pull request goes to) and
                             $DEFAULT_BRANCH; exits 1 when a check was not as it should be or the pull request goes to another branch
    pr_result.py timings     reads the jobs of run $RUN_ID of $REPO from GitHub and prints a table of each one's wait and run time
    pr_result.py mirror      for an event that changes nothing a check reads (an edit of the title or body of a pull request, a label): waits until the runs
                             of workflow $WORKFLOW (a file name, required) for commit $HEAD_SHA of $REPO that began before run $RUN_ID have ended
                             (at most $WAIT_MINUTES, default 120), then reads the check runs named $CHECK (default `pr-result`) of the commit that belong
                             to a pull_request run of that workflow for that commit, and exits 1 unless the newest one that is not run $RUN_ID passed

The verdict holds the `changes` job and the area jobs of pr.yml to what `pick-checks.py` selected: an area that was selected has run and passed,
one that was not selected was skipped. A job that is skipped when its area was selected is a failure, so that a wrong condition in pr.yml cannot
turn a check off, and `changes` itself must have passed: without its answer every area job is skipped, which is no pass.

The pick is made against the base of the pull request, so that a pull request that goes to a branch other than the default one (one that already
holds other changes) is picked on a smaller change than it will bring to the default branch. It is not judged: its result is a failure that names
the base. pr.yml also runs again when the base is edited, so that a pull request moved to the default branch is picked again.

An edit of the title or the body changes nothing the checks read, so it runs none of them again: `changes` and every area are skipped, and `pr-result`
says what the newest earlier `pr-result` of the same commit said. It has to say something and not be skipped: a later check of the same name counts for the
merge, and a skipped one reads as a pass that hides an earlier failure. The run of such an edit is in a group of its own (pr.yml, pr-changes.yml): a run
that queues behind one in progress takes the place of the run that waits in its group, whatever `cancel-in-progress` says, so an edit in the group of the
run that tests code would take the place of a push's run and leave the commit with no check. It therefore waits for the earlier runs of the commit itself
(`mirror` polls them, since the `pr-result` of a run exists only when its areas have ended); a result that is not there, not finished or not a success is a
failure. pr-changes.yml does the same for the edits and the labels its report does not read.

Only a result of a pull_request run of the same workflow, made for the commit itself, is followed: the run of each check run is read. The pull request of
a release snapshot is the one case of a run by hand that counts: when $HEAD_REF, the head branch of the pull request, is a snapshot branch and the run ran on
that branch.
"""

from __future__ import annotations

import json
import os
import re
import subprocess
import sys
import time
from collections.abc import Callable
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
}
# The areas that run beside and are not judged: they take long and report only (a survivor of the mutants, a proof that fails), so `pr-result` does not
# wait for them and does not look at them. They may skip a train branch.
ADVISORY_AREA_JOBS = {
    'mutation': ('area-mutation-rust', 'area-mutation-web'),
    'proofs': ('area-proofs-kani', 'area-proofs-tla'),
    'macos': ('area-macos',),
}
JUDGED_JOBS = frozenset(job for jobs in AREA_JOBS.values() for job in jobs)
ADVISORY_JOBS = frozenset(job for jobs in ADVISORY_AREA_JOBS.values() for job in jobs)
PASSED = 'success'
# A run by hand (workflow_dispatch) is for the branch of a release snapshot, which GitHub starts no checks for (release-snapshot.yml dispatches it
# there). On any other branch it checks the branch's own tip, not the merge with the default branch, and would put a `pr-result` on the pull
# request's head that never tested that merge.
SNAPSHOT_BRANCH = re.compile(r'test/keep-data-v[0-9]+\.[0-9]+\.[0-9]+')
DISPATCH_REF = re.compile(f'refs/heads/{SNAPSHOT_BRANCH.pattern}')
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


RUN_OF_CHECK = re.compile(r'/actions/runs/([0-9]+)(?:/|$)')


def run_id_of(check_run: dict) -> str | None:
    """The id of the workflow run a check run belongs to, from its address."""
    found = RUN_OF_CHECK.search(check_run.get('details_url') or '')
    return found.group(1) if found else None


def is_result_of(run: dict, workflow: str, sha: str, head_ref: str | None = None) -> bool:
    """Whether a workflow run is one whose result an edit may repeat: a run of `workflow` made for the commit `sha` itself, for a pull request. The pull
    request of a release snapshot (head branch `head_ref`) has no such run, its checks being started by hand on that branch (pr.yml, `dispatch_problems`):
    a run by hand counts for it, and only when it ran on the very branch that is the head of the pull request."""
    if run.get('path') != f'.github/workflows/{workflow}' or run.get('head_sha') != sha:
        return False
    if run.get('event') == 'pull_request':
        return True
    return run.get('event') == 'workflow_dispatch' and head_ref is not None and SNAPSHOT_BRANCH.fullmatch(head_ref) is not None and run.get('head_branch') == head_ref


def mirror(runs: list[dict], own_run_id: str, name: str = 'pr-result') -> tuple[bool, str]:
    """Whether the newest check run called `name` that is not the one of run `own_run_id` passed, and what to say about it."""
    earlier = [run for run in runs if run.get('name') == name and f'/actions/runs/{own_run_id}/' not in (run.get('details_url') or '')]
    if not earlier:
        return False, f'{name}: no earlier result for this commit to follow, and this event runs no check'
    newest = max(earlier, key=lambda run: int(run['id']))
    state = printable(newest.get('conclusion') or newest.get('status') or '?')
    if newest.get('conclusion') == 'success':
        return True, f'{name}: nothing this check reads changed; the newest earlier result of this commit passed ({state}), and nothing is run again'
    return False, f'{name}: nothing this check reads changed; the newest earlier result of this commit is {state}, not a pass'


# What a run of a workflow is while it has not ended.
RUNNING = frozenset({'queued', 'in_progress', 'waiting', 'pending', 'requested'})
WORKFLOW_FILE = re.compile(r'[a-z][a-z-]*\.yml')
POLL_SECONDS = 30
WAIT_MINUTES = 120


def running_before(runs: list[dict], own_run_id: str) -> list[dict]:
    """The runs that have not ended and began before run `own_run_id`: the ones whose result an edit repeats (a newer run is not its to wait for)."""
    own = int(own_run_id)
    return [run for run in runs if run.get('status') in RUNNING and int(run['id']) < own]


def follow(read_runs: Callable[[], list[dict]] | None, read_checks: Callable[[], list[dict]], own_run_id: str, name: str = 'pr-result', *,
           sleep: Callable[[float], None] = time.sleep, clock: Callable[[], float] = time.monotonic, wait_minutes: int = WAIT_MINUTES,
           say: Callable[[str], None] = print) -> tuple[bool, str]:
    """What an edit says: the result of the earlier runs of the commit once they have ended (`read_runs` lists them; None when there are none to wait
    for), as `mirror` reads it from the check runs `read_checks` lists. Runs still going after `wait_minutes` are no result."""
    started = clock()
    told = False
    while read_runs is not None:
        running = running_before(read_runs(), own_run_id)
        if not running:
            break
        if clock() - started >= wait_minutes * 60:
            ids = ', '.join(str(run['id']) for run in running)
            return False, f'{name}: run {ids} of this commit is still going after {wait_minutes} minutes, so what this edit repeats is not known'
        if not told:
            say(f'{name}: waiting for run {", ".join(str(run["id"]) for run in running)} of this commit, which this edit repeats the result of')
            told = True
        sleep(POLL_SECONDS)
    return mirror(read_checks(), own_run_id, name)


def read_workflow_runs(repo: str, workflow: str, sha: str) -> list[dict]:
    out = subprocess.run(
        ['gh', 'api', '--paginate', f'repos/{repo}/actions/workflows/{workflow}/runs?head_sha={sha}&event=pull_request&per_page=100', '--jq', '.workflow_runs[]'],
        capture_output=True, text=True, check=True,
    ).stdout
    return [json.loads(line) for line in out.splitlines() if line.strip()]


def read_check_runs(repo: str, sha: str, name: str = 'pr-result') -> list[dict]:
    out = subprocess.run(
        ['gh', 'api', '--paginate', f'repos/{repo}/commits/{sha}/check-runs?check_name={name}&filter=all&per_page=100', '--jq', '.check_runs[]'],
        capture_output=True, text=True, check=True,
    ).stdout
    return [json.loads(line) for line in out.splitlines() if line.strip()]


def read_workflow_run(repo: str, run_id: str) -> dict:
    out = subprocess.run(['gh', 'api', f'repos/{repo}/actions/runs/{run_id}'], capture_output=True, text=True, check=True).stdout
    run = json.loads(out)
    if not isinstance(run, dict):
        raise ValueError(run_id)
    return run


def results_of(check_runs: list[dict], read_run: Callable[[str], dict], workflow: str, sha: str, head_ref: str | None = None) -> list[dict]:
    """The check runs that belong to a run an edit may repeat (`is_result_of`). A check run whose run cannot be told is no result."""
    kept = []
    for check_run in check_runs:
        run_id = run_id_of(check_run)
        if run_id is not None and is_result_of(read_run(run_id), workflow, sha, head_ref):
            kept.append(check_run)
    return kept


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
    if argv[1:] == ['mirror']:
        try:
            name = os.environ.get('CHECK') or 'pr-result'
            if not re.fullmatch(r'[a-z][a-z-]*', name):
                raise ValueError(name)
            repo, sha, workflow = os.environ['REPO'], os.environ['HEAD_SHA'], os.environ.get('WORKFLOW') or None
            if workflow is not None and not WORKFLOW_FILE.fullmatch(workflow):
                raise ValueError(workflow)
            wait = os.environ.get('WAIT_MINUTES') or str(WAIT_MINUTES)
            if not wait.isdigit():
                raise ValueError(wait)
            if workflow is None:
                raise ValueError('WORKFLOW')
            ok, line = follow(lambda: read_workflow_runs(repo, workflow, sha),
                              lambda: results_of(read_check_runs(repo, sha, name), lambda run_id: read_workflow_run(repo, run_id), workflow, sha, os.environ.get('HEAD_REF') or None),
                              os.environ['RUN_ID'], name, wait_minutes=int(wait))
        except (KeyError, ValueError, subprocess.CalledProcessError):
            print('pr-result: the earlier results of this commit cannot be read')
            return 1
        print(line)
        return 0 if ok else 1
    print(__doc__)
    return 2


if __name__ == '__main__':
    sys.exit(main(sys.argv))
