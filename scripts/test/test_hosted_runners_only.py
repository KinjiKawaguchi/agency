"""Every job of every workflow runs on a runner GitHub hosts (docs/ci-runners.md): a literal image label, or a matrix of such labels, and nothing that picks a runner of ours.

The checks of this repository once ran on runners of the lab (labels `freccia-linux`, `freccia-small` and `agency-mutants`, chosen by the repository variables `LINUX_RUNNER` and
`HEAVY_LINUX_RUNNER`). They do not any more: a job that names a self-hosted label, a runner group, a list of labels or an expression would run on a machine nobody
has put there, and wait until the run is cancelled. This test fails for any such job, in any `.yml` or `.yaml` workflow.
"""

from __future__ import annotations

import re
import unittest
from pathlib import Path

import yaml

WORKFLOWS = Path(__file__).resolve().parents[2] / '.github' / 'workflows'
# The images GitHub hosts, as a job names them: `ubuntu-latest`, `ubuntu-24.04` and its Arm image, the Windows and macOS images, and `xcode-27` (GitHub's image with Xcode 27).
HOSTED = re.compile(r'^(ubuntu-(latest|\d\d\.\d\d)(-arm)?|windows-(latest|\d{4})|macos-(latest|\d+)|xcode-\d+)$')
MATRIX_RUNNER = re.compile(r'^\$\{\{ matrix\.(\w+) \}\}$')
# What no workflow may still name outside a comment (a comment is dropped when the file is read).
GONE = ('LINUX_RUNNER', 'freccia', 'agency-mutants', 'self-hosted')


def documents() -> dict[str, dict]:
    return {path.name: yaml.safe_load(path.read_text()) for path in sorted([*WORKFLOWS.glob('*.yml'), *WORKFLOWS.glob('*.yaml')])}


def matrix_values(job: dict, key: str) -> list[object] | None:
    """What `matrix.<key>` takes in the job: the list under the key and the key of each `include` entry; None when the matrix gives it no value (or is an expression)."""
    matrix = (job.get('strategy') or {}).get('matrix')
    if not isinstance(matrix, dict):
        return None
    values = matrix.get(key)
    found = list(values) if isinstance(values, list) else []
    found += [entry[key] for entry in matrix.get('include') or [] if isinstance(entry, dict) and key in entry]
    return found or None


def is_hosted(job: dict) -> bool:
    runs_on = job.get('runs-on')
    if not isinstance(runs_on, str):
        return False
    if HOSTED.match(runs_on):
        return True
    named = MATRIX_RUNNER.match(runs_on)
    values = matrix_values(job, named.group(1)) if named else None
    return values is not None and all(isinstance(value, str) and HOSTED.match(value) for value in values)


class EveryJobIsHosted(unittest.TestCase):
    def test_every_job_that_names_a_runner_names_a_hosted_image_or_a_matrix_of_them(self) -> None:
        found = 0
        for name, document in documents().items():
            for job_name, job in (document.get('jobs') or {}).items():
                if 'runs-on' not in job:
                    self.assertIn('uses', job, f'{name}: {job_name} names no runner and calls no workflow')
                    continue
                found += 1
                with self.subTest(workflow=name, job=job_name):
                    self.assertTrue(is_hosted(job), f"runs-on is {job['runs-on']!r}: only a literal hosted label, or a matrix of them, is allowed (docs/ci-runners.md)")
        self.assertGreater(found, 50, 'the jobs were found')

    def test_no_workflow_names_a_runner_of_ours_or_the_variables_that_chose_it(self) -> None:
        for name, document in documents().items():
            text = yaml.safe_dump(document)
            for word in GONE:
                with self.subTest(workflow=name, word=word):
                    self.assertNotIn(word, text)

    def test_the_matrix_runners_found_are_the_ones_of_the_workflows_that_have_one(self) -> None:
        # Adding a job that takes its runner from a matrix is a decision: the labels it takes are judged by is_hosted above.
        matrixed = {(name, job_name) for name, document in documents().items() for job_name, job in (document.get('jobs') or {}).items() if MATRIX_RUNNER.match(str(job.get('runs-on')))}
        self.assertEqual(matrixed, {('apple-page-tests.yml', 'page-process-mac'), ('desktop-prototype.yml', 'inbox'), ('release.yml', 'linux')})


class WhatCountsAsHosted(unittest.TestCase):
    def test_the_labels_of_the_images_github_hosts(self) -> None:
        for label in ('ubuntu-latest', 'ubuntu-24.04', 'ubuntu-26.04', 'windows-2022', 'windows-latest', 'macos-latest', 'macos-15', 'xcode-27', 'ubuntu-24.04-arm'):
            with self.subTest(label=label):
                self.assertTrue(is_hosted({'runs-on': label}))

    def test_every_other_way_to_pick_a_runner_is_not(self) -> None:
        for runs_on in ('self-hosted', 'freccia-linux', 'freccia-small', 'agency-mutants', ['self-hosted', 'linux'], ['ubuntu-latest'], {'group': 'lab'}, '${{ vars.LINUX_RUNNER }}',
                        "${{ vars.LINUX_RUNNER == 'freccia-linux' && 'freccia-small' || 'ubuntu-latest' }}", '${{ inputs.runner }}', 'ubuntu-latest ', 'ubuntu', 'macos-', 'xcode-', 'Ubuntu-Latest', ''):
            with self.subTest(runs_on=runs_on):
                self.assertFalse(is_hosted({'runs-on': runs_on}))

    def test_a_matrix_is_judged_by_every_value_it_can_give(self) -> None:
        job = {'runs-on': '${{ matrix.os }}'}
        self.assertTrue(is_hosted({**job, 'strategy': {'matrix': {'os': ['ubuntu-latest', 'windows-2022']}}}))
        self.assertTrue(is_hosted({**job, 'strategy': {'matrix': {'include': [{'os': 'macos-15'}, {'os': 'ubuntu-24.04'}]}}}))
        for matrix in ({'os': ['ubuntu-latest', 'freccia-linux']}, {'os': ['ubuntu-latest'], 'include': [{'os': 'self-hosted'}]}, {'other': ['ubuntu-latest']}, {'os': []}, {'os': [7]}, '${{ fromJSON(inputs.m) }}', {}):
            with self.subTest(matrix=matrix):
                self.assertFalse(is_hosted({**job, 'strategy': {'matrix': matrix}}))
        self.assertFalse(is_hosted(job))
        self.assertFalse(is_hosted({'runs-on': '${{ matrix.os }}', 'strategy': {}}))


if __name__ == '__main__':
    unittest.main()
