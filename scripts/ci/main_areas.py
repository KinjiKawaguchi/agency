"""The areas of main.yml and the jobs of pr.yml each one stands for, read from the two workflows (agency#3722).

main.yml calls one job for each area of pr.yml. An area of main that a merge train may have passed on the same tree has `needs: reuse` and the condition that leaves it
out when `reuse` names it; every other one runs whatever a train passed. `main_reuse.py` reads the train run of pr.yml for the jobs of an area, so the map from an area of
main to the jobs of pr.yml is needed too: the jobs `area-<area>` and `area-<area>-...` of pr.yml that call the same workflow. The models of main are two jobs of pr.yml
(`area-proofs-tla` and `area-proofs-tla-rules`); `area-desktop-installer` calls the workflow of `desktop-words` too, and is no part of it, since its name is not `area-desktop-words...`.

Read with the reader of `pr_areas.py` and as strict: a job of main.yml that is none of the two shapes, an area with no job of pr.yml, or a condition that names another area is an
error naming the file and the line, never an area left out.
"""

from __future__ import annotations

import re
from pathlib import Path
from typing import NamedTuple

from pr_areas import JOB_PREFIX, WORKFLOWS, WorkflowError, job_blocks, keys_of

MAIN_WORKFLOW = 'main.yml'
JUDGED_WORKFLOW = 'pr.yml'
REUSE_JOB = 'reuse'
SKIP_CONDITION = re.compile(r"\$\{\{ !cancelled\(\) && !contains\(fromJSON\(needs\.reuse\.outputs\.skip \|\| '\[\]'\), '(?P<area>[a-z0-9-]+)'\) \}\}")
USES = re.compile(r'\./\.github/workflows/(?P<file>[A-Za-z0-9_.-]+)')


class MainAreas(NamedTuple):
    skippable: tuple[str, ...]  # the areas a merge train may have passed, in the order of main.yml
    always: tuple[str, ...]  # the areas that run whatever a train passed
    pr_jobs: dict[str, tuple[str, ...]]  # area -> the `area-` jobs of pr.yml it stands for
    pr_only: tuple[str, ...]  # the `area-` jobs of pr.yml that no area of main stands for


def called_file(block: list[tuple[int, str]], name: str, where: str) -> str:
    """The file of the workflow a job calls; a job that calls none (or one of another repository) is an error at its `uses` line, or at its first line without one."""
    keys = keys_of(block)
    number, uses = keys['uses'] if 'uses' in keys else (block[0][0], '')
    matched = USES.fullmatch(uses)
    if matched is None:
        raise WorkflowError(f'{where}:{number}: {name} does not call a workflow of this repository')
    return matched['file']


def main_areas(text: str) -> tuple[dict[str, str], tuple[str, ...]]:
    """The area jobs of main.yml with the workflow each calls, and the ones with the skip condition; the other jobs of the file (`reuse`, `night-red`) call nothing."""
    blocks = job_blocks(text, MAIN_WORKFLOW)
    called: dict[str, str] = {}
    skippable: list[str] = []
    for name, block in blocks.items():
        keys = keys_of(block)
        if 'uses' not in keys:
            continue
        called[name] = called_file(block, name, MAIN_WORKFLOW)
        condition = SKIP_CONDITION.fullmatch(keys['if'][1]) if 'if' in keys else None
        if 'if' in keys or 'needs' in keys:
            number = (keys.get('if') or keys['needs'])[0]
            needs = keys['needs'][1] if 'needs' in keys else ''
            if condition is None or condition['area'] != name or needs != REUSE_JOB:
                raise WorkflowError(f'{MAIN_WORKFLOW}:{number}: {name} has a condition or a need that is not `needs: {REUSE_JOB}` with the condition that leaves it out when {REUSE_JOB} names it')
            skippable.append(name)
    return called, tuple(skippable)


def judged_jobs(text: str) -> dict[str, str]:
    """The `area-` jobs of pr.yml and the workflow each calls."""
    return {name: called_file(block, name, JUDGED_WORKFLOW) for name, block in job_blocks(text, JUDGED_WORKFLOW).items() if name.startswith(JOB_PREFIX)}


def read_main_areas(directory: Path = WORKFLOWS) -> MainAreas:
    called, skippable = main_areas((directory / MAIN_WORKFLOW).read_text())
    judged = judged_jobs((directory / JUDGED_WORKFLOW).read_text())
    pr_jobs: dict[str, tuple[str, ...]] = {}
    for area, file in called.items():
        mine = tuple(job for job, workflow in judged.items() if workflow == file and job in (f'{JOB_PREFIX}{area}', *(j for j in judged if j.startswith(f'{JOB_PREFIX}{area}-'))))
        if not mine:
            raise WorkflowError(f'{MAIN_WORKFLOW}: the area {area} calls {file}, which no job {JOB_PREFIX}{area} or {JOB_PREFIX}{area}-... of {JUDGED_WORKFLOW} calls')
        pr_jobs[area] = mine
    standing = {job for jobs in pr_jobs.values() for job in jobs}
    return MainAreas(skippable, tuple(area for area in called if area not in skippable), pr_jobs, tuple(job for job in judged if job not in standing))
