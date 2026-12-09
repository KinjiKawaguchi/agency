#!/usr/bin/env python3
"""The result of the checks of a pull request, and how long each job took (agency#1823, pr.yml).

    pr_result.py verdict     reads $NEEDS (the `needs` context of the `pr-result` job as JSON), $BASE_REF (the branch the pull request goes to) and
                             $DEFAULT_BRANCH; exits 1 when a check was not as it should be or the pull request goes to another branch
    pr_result.py timings     reads the jobs of run $RUN_ID of $REPO from GitHub and prints a table of each one's wait and run time
    pr_result.py mirror      for an event that changes nothing a check reads (an edit of the title or body of a pull request, a label): reads the check runs
                             named $CHECK (default `pr-result`) of commit $HEAD_SHA of $REPO and exits 1 unless the newest one that is not run $RUN_ID passed;
                             for `pr-result`, unless the areas of that one passed (its title check is not followed: the run checks the title anew)

The verdict holds the `changes` job and the area jobs of pr.yml to what `pick-checks.py` selected: an area that was selected has run and passed,
one that was not selected was skipped. A job that is skipped when its area was selected is a failure, so that a wrong condition in pr.yml cannot
turn a check off, and `changes` itself must have passed: without its answer every area job is skipped, which is no pass.

The pick is made against the base of the pull request, so that a pull request that goes to a branch other than the default one (one that already
holds other changes) is picked on a smaller change than it will bring to the default branch. It is not judged: its result is a failure that names
the base. pr.yml also runs again when the base is edited, so that a pull request moved to the default branch is picked again.

An edit of the title or the body changes nothing the checks read, so it runs none of them again: `changes` and every area are skipped, and `pr-result`
says what the areas of the newest earlier `pr-result` of the same commit came to: its verdict step, or the step that followed an earlier one in a
run for an edit. Its title check is not followed, since an edit can be what fixes the title: pr.yml checks the title of each run anew. It has to say something and not be skipped: a later check of the same name counts for the
merge, and a skipped one reads as a pass that hides an earlier failure. The run of such an edit is in a group of its own (pr.yml: a run that waits in the group of a push takes the place of the push's own pending run, which
then never starts), and waits here until every other run of the workflow for the same commit has ended; a result that is not there, not finished or not a
success is a failure. A check run that was cancelled is no result: it is a run that was replaced, and the newest one that ended is followed. pr-changes.yml does the same for
the edits and the labels its report does not read.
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
from pathlib import Path

sys.path.append(str(Path(__file__).resolve().parent))

from github_api import Gh  # noqa: E402
from pr_areas import read_areas  # noqa: E402

# The areas pr.yml judges and the jobs of each (one for each workflow the area runs), read from pr.yml in the tree this script is in: for a pull
# request, the default branch the merge commit was made on, as the script itself. The areas of pr-advisory.yml run beside and are not judged: they
# take long and report only (a survivor of the mutants), so `pr-result` does not wait for them and does not look at them. They may skip a train
# branch. A workflow that does not say its areas in the form pr_areas.py reads stops the verdict here, before any job is looked at.
AREAS = read_areas()
AREA_JOBS = AREAS.judged
ADVISORY_AREA_JOBS = AREAS.advisory
JUDGED_JOBS = AREAS.judged_jobs
# Jobs that pr.yml of the default branch still runs for an area and that the run being judged may no longer have, because the pull request under judgement
# removes them: one the run does not have is not held against it. A run that has one is judged as for any other job. A pull request cannot remove a job
# otherwise: the verdict is the default branch's and waits for every job the default branch names. The pull request that removes the job also removes the name.
RETIRED_JOBS = frozenset({'area-desktop-installer'})
ADVISORY_JOBS = AREAS.advisory_jobs
PASSED = 'success'
# A run by hand (workflow_dispatch) is accepted for the branch of a release snapshot. It is not the pull request's own run, so the ruleset does not count
# its pr-result (release-snapshot.yml approves the pull request's held pull_request run instead). On any other branch it checks the branch's own tip, not the merge with the default branch, and would put a `pr-result` on the pull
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
        results = {job: (needs.get(job) or {}).get('result', 'not there') for job in jobs if job in needs or job not in RETIRED_JOBS}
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


# The steps of pr-result (pr.yml) whose outcome is what its areas came to: the verdict, or in a run for an edit the step that followed an earlier one.
VERDICT_STEP = 'Every area the change picked passed, and the others were left out'
MIRROR_STEP = 'The title or body was edited, and nothing is run again; the result is the earlier one'


def areas_outcome(steps: list[dict]) -> str | None:
    """The conclusion of the step of a pr-result job that judged its areas, or None when neither ran; the title check is not one of them."""
    ran = [step for step in steps if step.get('name') in (VERDICT_STEP, MIRROR_STEP) and step.get('conclusion') not in (None, 'skipped')]
    return ran[0].get('conclusion') if len(ran) == 1 else None


def mirror(runs: list[dict], own_run_id: str, name: str = 'pr-result', outcome_of: Callable[[dict], str | None] | None = None) -> tuple[bool, str]:
    """Whether the newest check run called `name` that is not the one of run `own_run_id` passed, and what to say about it.

    `outcome_of` reads the part of a run to follow (for pr-result, its areas); without it, the run's own conclusion is followed.
    """
    earlier = [run for run in runs if run.get('name') == name and f'/actions/runs/{own_run_id}/' not in (run.get('details_url') or '') and run.get('conclusion') != 'cancelled']
    if not earlier:
        return False, f'{name}: no earlier result for this commit to follow, and this event runs no check'
    newest = max(earlier, key=lambda run: int(run['id']))
    outcome = newest.get('conclusion') if outcome_of is None else outcome_of(newest)
    state = printable(outcome or newest.get('status') or '?')
    if outcome == 'success':
        return True, f'{name}: nothing this check reads changed; the newest earlier result of this commit passed ({state}), and nothing is run again'
    return False, f'{name}: nothing this check reads changed; the newest earlier result of this commit is {state}, not a pass'


UNFINISHED = ('queued', 'in_progress', 'waiting', 'pending', 'requested')
# An edit follows the run of the same commit however long that run takes, up to the cap of the job that waits: pr.yml's pr-result and pr-changes.yml's job allow
# WAIT_SECONDS plus a margin (scripts/test/test_edit_waits.py holds the two together). A run of an Apple change lasts long (its build jobs alone allow 30 to 40 minutes
# each), and a wait shorter than the run left the edit red until it was run again by hand (agency#2222).
WAIT_SECONDS = 3 * 60 * 60
# The wait asks every WAIT_EVERY seconds while a run of ordinary length may still end (about 6 minutes), and every SLOW_EVERY seconds after SLOW_AFTER seconds, so
# that a long wait is about 200 reads, not a loop.
WAIT_EVERY = 15
SLOW_AFTER = 5 * 60
SLOW_EVERY = 60
MAX_FAILED_READS = 3


def unfinished_runs(runs: list[dict], own_run_id: str, workflow: str) -> list[dict]:
    """The runs of `workflow` before this one that have not ended (a run of the same commit: a push's, or an earlier edit's, which an edit follows).

    A later run is not waited for: it waits for this one when it is an edit in the same group, and both would wait for each other.
    """
    return [run for run in runs if run.get('name') == workflow and int(run['id']) < int(own_run_id) and run.get('status') in UNFINISHED]


def wait_for_earlier_runs(read: Callable[[], list[dict]], own_run_id: str, workflow: str, sleep: Callable[[float], None] | None = None,
                          limit: int = WAIT_SECONDS, every: int = WAIT_EVERY, slow_after: int = SLOW_AFTER, slow_every: int = SLOW_EVERY) -> list[dict]:
    """Polls until no other run of `workflow` for the commit is unfinished; returns the ones still unfinished after `limit` seconds (none when all ended).

    It asks every `every` seconds until `slow_after` seconds have passed, and every `slow_every` seconds after that. The last ask is at the limit, so that a run that
    ended meanwhile counts. Over a wait of hours a read that fails after others have succeeded is asked again at the next time, up to `MAX_FAILED_READS` in a row: one
    blip of the network is not the end of the wait. The first read that fails, and the read at the limit, are errors: without them nothing is known of the runs.
    """
    waited, has_read = 0, False
    # mutants: skip next line: a failure before the first read that succeeded is an error whatever the count is, and the count is reset by that read
    failed_in_a_row = 0
    while True:
        step = every if waited < slow_after else slow_every
        is_last = waited + step > limit
        try:
            left: list[dict] | None = unfinished_runs(read(), own_run_id, workflow)
            has_read, failed_in_a_row = True, 0
        except (subprocess.CalledProcessError, ValueError):
            failed_in_a_row += 1
            if is_last or not has_read or failed_in_a_row >= MAX_FAILED_READS:
                raise
            left = None  # not known: asked again at the next time
        if left == [] or is_last:
            return left or []
        (sleep or time.sleep)(step)
        waited += step


def read_runs(repo: str, sha: str) -> list[dict]:
    return Gh().pages(f'repos/{repo}/actions/runs?head_sha={sha}&event=pull_request&per_page=100', 'workflow_runs')


def read_check_runs(repo: str, sha: str, name: str = 'pr-result') -> list[dict]:
    return Gh().pages(f'repos/{repo}/commits/{sha}/check-runs?check_name={name}&filter=all&per_page=100', 'check_runs')


def read_steps(repo: str, check_run: dict) -> list[dict]:
    """The steps of the job a check run of Actions stands for (its id is the job's)."""
    job = Gh().get(f'repos/{repo}/actions/jobs/{int(check_run["id"])}')
    steps = job.get('steps') if isinstance(job, dict) else None
    if not isinstance(steps, list) or not all(isinstance(step, dict) for step in steps):
        raise ValueError('the steps of the job cannot be read')
    return steps


def read_jobs(repo: str, run_id: str) -> list[dict]:
    return Gh().pages(f'repos/{repo}/actions/runs/{run_id}/jobs?per_page=100', 'jobs')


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
        # A table for people to read: the jobs that GitHub does not give (a server error) leave the table out and do not turn the required check red.
        try:
            print('\n'.join(timings(read_jobs(os.environ['REPO'], os.environ['RUN_ID']))))
        except (KeyError, ValueError, subprocess.CalledProcessError):
            print('The jobs of this run could not be read, so there is no table of their times.')
        return 0
    if argv[1:] == ['mirror']:
        try:
            name = os.environ.get('CHECK') or 'pr-result'
            if not re.fullmatch(r'[a-z][a-z-]*', name):
                raise ValueError(name)
            repo = os.environ['REPO']
            # An edit runs in a group of its own: the run it follows may still be going, or queued.
            head, own = os.environ['HEAD_SHA'], os.environ['RUN_ID']
            left = wait_for_earlier_runs(lambda: read_runs(repo, head), own, os.environ.get('GITHUB_WORKFLOW') or 'pr')
            if left:
                print(f'{name}: the earlier run of this commit has not ended in {WAIT_SECONDS // 60} minutes ({", ".join(str(run["id"]) for run in left)}), so there is no result to follow')
                return 1
            # pr-result checks the title in each run: an edit follows only what its areas came to (pr-changes has no such step and is followed whole).
            outcome_of = (lambda run: areas_outcome(read_steps(repo, run))) if name == 'pr-result' else None
            ok, line = mirror(read_check_runs(repo, os.environ['HEAD_SHA'], name), os.environ['RUN_ID'], name, outcome_of)
        except (KeyError, ValueError, subprocess.CalledProcessError):
            print('pr-result: the earlier results of this commit cannot be read')
            return 1
        print(line)
        return 0 if ok else 1
    print(__doc__)
    return 2


if __name__ == '__main__':
    sys.exit(main(sys.argv))
