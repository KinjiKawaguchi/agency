"""The areas of the pull request checks and the jobs of each, read from the workflows that run them (agency#2376).

An area is a name the picker (`pick-checks.py`) prints as `<area>=true|false`. pr.yml runs the areas that `pr-result` judges: its `changes` job
declares them as outputs, and each `area-<job>` of it runs when `needs.changes.outputs.<area> == 'true'`. pr-advisory.yml runs the areas that only
report, the same way under its `pick-advisory` job. So an area is judged or advisory by the workflow it is in, and the two workflows and the
picker are the only places that name the areas: `pr_result.py` and `compare-picks.py` read the map here instead of holding a copy.

The workflows are read with a reader of the few lines that say this, not with a YAML library, since the runner's Python has none. It fails
closed: an `area-` job whose condition is not one of the picker's outputs, an output that no job runs, or a line it cannot place is an error
naming the file and the line, never an area left out. scripts/test/test_pr_areas.py holds the reader to a YAML parse of the same files.
"""

from __future__ import annotations

import re
from pathlib import Path
from typing import NamedTuple

WORKFLOWS = Path(__file__).resolve().parents[2] / '.github' / 'workflows'
JUDGED_WORKFLOW = ('pr.yml', 'changes')
ADVISORY_WORKFLOW = ('pr-advisory.yml', 'pick-advisory')
JOB_PREFIX = 'area-'

JOB = re.compile(r'  (?P<name>[A-Za-z0-9_-]+):[ \t]*')
KEY = re.compile(r'    (?P<key>[A-Za-z0-9_-]+):(?:[ \t]+(?P<value>.*?))?[ \t]*')
OUTPUT = re.compile(r'      (?P<area>[a-z0-9-]+): \$\{\{ steps\.pick\.outputs\.(?P<same>[a-z0-9-]+) \}\}[ \t]*')
CONDITION = re.compile(r"needs\.(?P<picker>[A-Za-z0-9_-]+)\.outputs\.(?P<area>[a-z0-9-]+) == 'true'")


class Areas(NamedTuple):
    judged: dict[str, tuple[str, ...]]  # area -> the `area-` jobs of pr.yml that run it, in the order of the file
    advisory: dict[str, tuple[str, ...]]  # the same for pr-advisory.yml

    @property
    def judged_jobs(self) -> frozenset[str]:
        return frozenset(job for jobs in self.judged.values() for job in jobs)

    @property
    def advisory_jobs(self) -> frozenset[str]:
        return frozenset(job for jobs in self.advisory.values() for job in jobs)


class WorkflowError(ValueError):
    """A workflow that does not say its areas in the form this reader knows."""


def is_content(line: str) -> bool:
    stripped = line.strip()
    return stripped != '' and not stripped.startswith('#')


def job_blocks(text: str, name: str) -> dict[str, list[tuple[int, str]]]:
    """The lines of each job under the top-level `jobs:` key, with their line numbers, by job name."""
    blocks: dict[str, list[tuple[int, str]]] = {}
    current: list[tuple[int, str]] | None = None
    inside = False
    for number, line in enumerate(text.splitlines(), start=1):
        if not is_content(line):
            continue
        if not line.startswith(' '):
            inside = line.rstrip() == 'jobs:'
            current = None
            continue
        if not inside:
            continue
        job = JOB.fullmatch(line)
        if job is not None:
            if job['name'] in blocks:
                raise WorkflowError(f'{name}:{number}: the job {job["name"]} is there twice')
            current = blocks.setdefault(job['name'], [])
        elif current is None or not line.startswith('    '):
            raise WorkflowError(f'{name}:{number}: a line of jobs that is not in a job')
        else:
            current.append((number, line))
    return blocks


def keys_of(block: list[tuple[int, str]]) -> dict[str, tuple[int, str]]:
    """The keys of one job (four spaces in) and their values, with the line of each."""
    found: dict[str, tuple[int, str]] = {}
    for number, line in block:
        key = KEY.fullmatch(line)
        if key is not None:
            found[key['key']] = (number, key['value'] or '')
    return found


def outputs_of(block: list[tuple[int, str]], name: str) -> tuple[str, ...]:
    """The areas the picker job declares as outputs, each passing on the picker's own output of the same name."""
    areas: list[str] = []
    within = False
    for number, line in block:
        if KEY.fullmatch(line) is not None:
            within = line.strip() == 'outputs:'
            continue
        if not within or not line.startswith('      '):
            continue
        output = OUTPUT.fullmatch(line)
        if output is None or output['area'] != output['same']:
            raise WorkflowError(f'{name}:{number}: an output that is not an area of the picker: {line.strip()}')
        areas.append(output['area'])
    return tuple(areas)


def areas_of(text: str, name: str, picker: str) -> dict[str, tuple[str, ...]]:
    """The areas one workflow runs and the `area-` jobs of each, in the order of the jobs in the file."""
    blocks = job_blocks(text, name)
    if picker not in blocks:
        raise WorkflowError(f'{name}: no job {picker}, which picks the areas')
    declared = outputs_of(blocks[picker], name)
    found: dict[str, list[str]] = {}
    for job, block in blocks.items():
        if not job.startswith(JOB_PREFIX):
            continue
        keys = keys_of(block)
        number, condition = keys.get('if', (block[0][0] if block else 0, ''))
        matched = CONDITION.fullmatch(condition)
        needs = keys['needs'][1] if 'needs' in keys else ''
        if matched is None or matched['picker'] != picker or needs != picker:
            raise WorkflowError(f"{name}:{number}: {job} does not run on one area: it needs {picker} and runs if needs.{picker}.outputs.<area> == 'true'")
        if matched['area'] not in declared:
            raise WorkflowError(f'{name}:{number}: {job} runs on {matched["area"]}, which {picker} does not declare')
        found.setdefault(matched['area'], []).append(job)
    idle = [area for area in declared if area not in found]
    if idle:
        raise WorkflowError(f'{name}: {picker} declares {", ".join(idle)}, which no {JOB_PREFIX} job runs')
    return {area: tuple(jobs) for area, jobs in found.items()}


def read_areas(directory: Path = WORKFLOWS) -> Areas:
    """The judged and the advisory areas of the workflows in a directory; an area in both is an error."""
    judged = areas_of((directory / JUDGED_WORKFLOW[0]).read_text(), *JUDGED_WORKFLOW)
    advisory = areas_of((directory / ADVISORY_WORKFLOW[0]).read_text(), *ADVISORY_WORKFLOW)
    both = sorted(set(judged) & set(advisory))
    if both:
        raise WorkflowError(f'{", ".join(both)}: in {JUDGED_WORKFLOW[0]} and in {ADVISORY_WORKFLOW[0]}; an area is judged or it reports, not both')
    return Areas(judged, advisory)
