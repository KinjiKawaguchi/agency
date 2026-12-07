"""The areas of the pull request checks are read from pr.yml and pr-advisory.yml (agency#2376): the reader agrees with a YAML parse of them, the
picker names the same areas, a workflow it cannot read is an error, and an area added to the workflows and the picker alone reaches pr_result.py
and compare-picks.py."""

from __future__ import annotations

import importlib.util
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
WORKFLOWS = ROOT / '.github' / 'workflows'
sys.path.insert(0, str(ROOT / 'scripts' / 'ci'))

import pr_areas  # noqa: E402

SPEC = importlib.util.spec_from_file_location('pick_checks_of_areas', ROOT / 'scripts' / 'ci' / 'pick-checks.py')
PICK = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(PICK)
CONDITION = re.compile(r"needs\.([a-z-]+)\.outputs\.([a-z0-9-]+) == 'true'")


def parsed_areas(name: str, picker: str) -> dict[str, tuple[str, ...]]:
    """The areas of a workflow as a YAML parse gives them: the `area-` jobs, by the output their condition reads."""
    jobs = yaml.safe_load((WORKFLOWS / name).read_text())['jobs']
    found: dict[str, list[str]] = {}
    for job, body in jobs.items():
        if job.startswith('area-'):
            matched = CONDITION.fullmatch(body['if'])
            assert matched is not None and matched[1] == picker and body['needs'] == picker, job
            found.setdefault(matched[2], []).append(job)
    return {area: tuple(names) for area, names in found.items()}


def workflow(outputs: str, jobs: str, picker: str = 'changes') -> str:
    """A workflow with a picker job declaring `outputs` (one area per line) and the `jobs` after it."""
    declared = ''.join(f'      {area}: ${{{{ steps.pick.outputs.{area} }}}}\n' for area in outputs.split())
    return (f'name: x\n\non:\n  pull_request:\n\njobs:\n  {picker}:\n    runs-on: ubuntu-latest\n    outputs:\n{declared}'
            f'    steps:\n      - id: pick\n        run: |\n          echo a=true\n\n{jobs}')


def job(name: str, area: str, picker: str = 'changes', needs: str | None = None) -> str:
    return f'  {name}:\n    needs: {needs or picker}\n    if: needs.{picker}.outputs.{area} == \'true\'\n    uses: ./.github/workflows/{area}.yml\n'


class TheRealWorkflows(unittest.TestCase):
    def test_the_reader_finds_what_a_yaml_parse_finds_in_the_same_order(self) -> None:
        areas = pr_areas.read_areas()
        self.assertEqual(areas.judged, parsed_areas('pr.yml', 'changes'))
        self.assertEqual(areas.advisory, parsed_areas('pr-advisory.yml', 'pick-advisory'))
        self.assertEqual(list(areas.judged), list(parsed_areas('pr.yml', 'changes')))

    def test_every_output_of_each_picker_job_is_an_area_the_reader_found(self) -> None:
        areas = pr_areas.read_areas()
        for name, picker, found in (('pr.yml', 'changes', areas.judged), ('pr-advisory.yml', 'pick-advisory', areas.advisory)):
            with self.subTest(name):
                outputs = yaml.safe_load((WORKFLOWS / name).read_text())['jobs'][picker]['outputs']
                self.assertEqual(set(outputs), set(found))

    def test_the_picker_names_exactly_the_areas_of_the_two_workflows(self) -> None:
        # The one list of area names: an area the picker prints that no workflow runs, or one a workflow runs that the picker never prints, fails here.
        areas = pr_areas.read_areas()
        self.assertEqual(set(PICK.AREAS), set(areas.judged) | set(areas.advisory))
        self.assertEqual(len(PICK.AREAS), len(set(PICK.AREAS)))

    def test_the_jobs_of_each_kind_are_those_of_its_areas(self) -> None:
        areas = pr_areas.read_areas()
        self.assertEqual(areas.judged_jobs, frozenset(job for jobs in areas.judged.values() for job in jobs))
        self.assertEqual(areas.advisory_jobs, frozenset(job for jobs in areas.advisory.values() for job in jobs))
        self.assertIn('area-android-inbox', areas.judged_jobs)
        self.assertIn('area-macos', areas.advisory_jobs)
        self.assertFalse(areas.judged_jobs & areas.advisory_jobs)


class TheReader(unittest.TestCase):
    def test_an_area_with_two_jobs_keeps_both_in_the_order_of_the_file(self) -> None:
        text = workflow('a b', job('area-b1', 'b') + '\n  # a comment between jobs\n' + job('area-a', 'a') + job('area-b2', 'b'))
        self.assertEqual(pr_areas.areas_of(text, 'x.yml', 'changes'), {'b': ('area-b1', 'area-b2'), 'a': ('area-a',)})

    def test_a_job_that_is_not_an_area_is_not_read(self) -> None:
        other = '  pr-result:\n    needs: [changes, area-a]\n    if: always()\n    runs-on: ubuntu-latest\n'
        self.assertEqual(pr_areas.areas_of(workflow('a', job('area-a', 'a') + other), 'x.yml', 'changes'), {'a': ('area-a',)})

    def test_only_the_jobs_key_holds_jobs(self) -> None:
        text = workflow('a', job('area-a', 'a')) + 'later:\n  area-b:\n    needs: changes\n    if: always()\n'
        self.assertEqual(pr_areas.areas_of(text, 'x.yml', 'changes'), {'a': ('area-a',)})
        before = 'env:\n  area-c:\n    if: nothing\n' + workflow('a', job('area-a', 'a'))
        self.assertEqual(pr_areas.areas_of(before, 'x.yml', 'changes'), {'a': ('area-a',)})

    def test_the_lines_of_steps_are_not_outputs(self) -> None:
        text = workflow('a', job('area-a', 'a')).replace('    steps:\n', '    steps:\n      - name: not an output\n')
        self.assertEqual(pr_areas.areas_of(text, 'x.yml', 'changes'), {'a': ('area-a',)})

    def test_lines_of_the_picker_before_its_first_key_are_not_outputs(self) -> None:
        text = workflow('a', job('area-a', 'a')).replace('  changes:\n', '  changes:\n      not-an-output\n')
        self.assertEqual(pr_areas.areas_of(text, 'x.yml', 'changes'), {'a': ('area-a',)})

    def test_indented_lines_before_the_first_key_of_the_file_are_not_jobs(self) -> None:
        text = '  area-c:\n    if: nothing\n' + workflow('a', job('area-a', 'a'))
        self.assertEqual(pr_areas.areas_of(text, 'x.yml', 'changes'), {'a': ('area-a',)})

    def assert_refused(self, text: str, *words: str, picker: str = 'changes') -> None:
        with self.assertRaises(pr_areas.WorkflowError) as caught:
            pr_areas.areas_of(text, 'x.yml', picker)
        for word in words:
            self.assertIn(word, str(caught.exception))

    def test_a_job_that_runs_on_something_other_than_one_area_is_refused(self) -> None:
        for condition in ('always()', "needs.changes.outputs.a == 'true' || needs.changes.outputs.b == 'true'", "${{ needs.changes.outputs.a == 'true' }}",
                          "needs.changes.outputs.a != 'true'", "needs.other.outputs.a == 'true'"):
            with self.subTest(condition):
                bad = job('area-a', 'a').replace("needs.changes.outputs.a == 'true'", condition)
                self.assert_refused(workflow('a', job('area-z', 'a') + bad), 'x.yml:', 'area-a', 'does not run on one area')

    def test_a_job_without_a_condition_is_refused_at_its_first_line(self) -> None:
        text = workflow('a', job('area-a', 'a') + '  area-b:\n    needs: changes\n    uses: ./.github/workflows/b.yml\n')
        line = text.splitlines().index('    needs: changes', text.splitlines().index('  area-b:')) + 1
        self.assert_refused(text, f'x.yml:{line}:', 'area-b')

    def test_a_job_with_no_lines_is_refused(self) -> None:
        self.assert_refused(workflow('a', job('area-a', 'a') + '  area-b:\n'), 'x.yml:0:', 'area-b')

    def test_a_job_that_needs_another_job_or_none_is_refused(self) -> None:
        self.assert_refused(workflow('a', job('area-a', 'a', needs='[changes, build]')), 'area-a', 'needs changes')
        self.assert_refused(workflow('a', job('area-a', 'a').replace('    needs: changes\n', '')), 'area-a', 'needs changes')

    def test_a_job_on_an_area_the_picker_does_not_declare_is_refused(self) -> None:
        self.assert_refused(workflow('a', job('area-a', 'a') + job('area-b', 'b')), 'area-b', 'runs on b', 'does not declare')

    def test_an_area_no_job_runs_is_refused(self) -> None:
        self.assert_refused(workflow('a b c', job('area-a', 'a')), 'declares b, c', 'which no area- job runs')

    def test_an_output_that_passes_on_another_name_is_refused(self) -> None:
        text = workflow('a', job('area-a', 'a')).replace('a: ${{ steps.pick.outputs.a }}', 'a: ${{ steps.pick.outputs.b }}')
        self.assert_refused(text, 'an output that is not an area of the picker')
        self.assert_refused(workflow('a', job('area-a', 'a')).replace('    outputs:\n', '    outputs:\n      b: fixed\n'), 'b: fixed')

    def test_a_job_named_twice_is_refused(self) -> None:
        self.assert_refused(workflow('a', job('area-a', 'a') + job('area-a', 'a')), 'area-a is there twice')

    def test_a_line_that_is_in_no_job_is_refused(self) -> None:
        self.assert_refused(workflow('a', job('area-a', 'a') + '  - stray\n'), 'not in a job')
        self.assert_refused('jobs:\n    needs: changes\n' + workflow('a', job('area-a', 'a')).split('jobs:\n', 1)[1], 'x.yml:2:', 'not in a job')

    def test_a_workflow_without_the_picker_is_refused(self) -> None:
        self.assert_refused(workflow('a', job('area-a', 'a', picker='pick')), 'no job pick-advisory', picker='pick-advisory')

    def test_an_area_judged_and_advisory_is_refused(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            Path(folder, 'pr.yml').write_text(workflow('a b', job('area-a', 'a') + job('area-b', 'b')))
            Path(folder, 'pr-advisory.yml').write_text(workflow('b', job('area-b2', 'b', picker='pick-advisory'), picker='pick-advisory'))
            with self.assertRaises(pr_areas.WorkflowError) as caught:
                pr_areas.read_areas(Path(folder))
            self.assertIn('b: in pr.yml and in pr-advisory.yml', str(caught.exception))
            Path(folder, 'pr-advisory.yml').write_text(workflow('c', job('area-c', 'c', picker='pick-advisory'), picker='pick-advisory'))
            self.assertEqual(pr_areas.read_areas(Path(folder)), pr_areas.Areas({'a': ('area-a',), 'b': ('area-b',)}, {'c': ('area-c',)}))


class AnAreaAddedInTheWorkflowsAlone(unittest.TestCase):
    """A copy of the scripts and of the two workflows with one judged and one advisory area more, in pr.yml, pr-advisory.yml and the picker only."""

    @classmethod
    def setUpClass(cls) -> None:
        cls.folder = tempfile.TemporaryDirectory()
        root = Path(cls.folder.name)
        shutil.copytree(ROOT / 'scripts' / 'ci', root / 'scripts' / 'ci', ignore=shutil.ignore_patterns('__pycache__'))
        (root / '.github' / 'workflows').mkdir(parents=True)
        cls.add(root, 'pr.yml', 'changes', 'throwaway', 'area-throwaway')
        cls.add(root, 'pr-advisory.yml', 'pick-advisory', 'throwaway-report', 'area-throwaway-report')
        picker = root / 'scripts' / 'ci' / 'pick-checks.py'
        text = picker.read_text()
        assert text.count("AREAS = ('rust', ") == 1
        picker.write_text(text.replace("AREAS = ('rust', ", "AREAS = ('throwaway', 'throwaway-report', 'rust', "))
        cls.root = root
        cls.areas = pr_areas.read_areas(root / '.github' / 'workflows')

    @classmethod
    def tearDownClass(cls) -> None:
        cls.folder.cleanup()

    @staticmethod
    def add(root: Path, name: str, picker: str, area: str, job_name: str) -> None:
        text = (WORKFLOWS / name).read_text()
        marker = f'  {picker}:\n'
        start = text.index(marker)
        outputs = text.index('    outputs:\n', start) + len('    outputs:\n')
        text = text[:outputs] + f'      {area}: ${{{{ steps.pick.outputs.{area} }}}}\n' + text[outputs:]
        text = text.rstrip('\n') + '\n\n' + job(job_name, area, picker=picker)
        (root / '.github' / 'workflows' / name).write_text(text)

    def run_copy(self, code: str, env: dict | None = None) -> subprocess.CompletedProcess:
        return subprocess.run([sys.executable, '-I', '-B', '-c', code], capture_output=True, text=True, cwd=self.root,
                              env={**os.environ, **(env or {})}, timeout=60)

    def verdict(self, result: str) -> subprocess.CompletedProcess:
        needs = {'changes': {'result': 'success', 'outputs': {area: ('true' if area == 'throwaway' else 'false') for area in self.areas.judged}}}
        for jobs in self.areas.judged.values():
            for name in jobs:
                needs[name] = {'result': 'skipped', 'outputs': {}}
        needs['area-throwaway'] = {'result': result, 'outputs': {}}
        env = {'NEEDS': json.dumps(needs), 'BASE_REF': 'main', 'DEFAULT_BRANCH': 'main', 'GITHUB_EVENT_NAME': 'pull_request'}
        return subprocess.run([sys.executable, '-I', '-B', str(self.root / 'scripts' / 'ci' / 'pr_result.py'), 'verdict'], capture_output=True,
                              text=True, env={**os.environ, **env}, timeout=60)

    def test_pr_result_judges_the_new_area(self) -> None:
        passed = self.verdict('success')
        self.assertEqual(passed.returncode, 0, passed.stdout + passed.stderr)
        self.assertIn('throwaway: picked=true area-throwaway=success', passed.stdout)
        failed = self.verdict('failure')
        self.assertEqual(failed.returncode, 1, failed.stdout + failed.stderr)
        self.assertIn('throwaway: picked, so area-throwaway should be success, it is failure', failed.stdout)

    def test_pr_result_knows_the_new_advisory_job_and_does_not_judge_it(self) -> None:
        shown = self.run_copy('import sys; sys.path.insert(0, "scripts/ci"); import pr_result; '
                              'print(sorted(pr_result.ADVISORY_AREA_JOBS["throwaway-report"]), "throwaway-report" in pr_result.AREA_JOBS)')
        self.assertEqual(shown.stdout.strip(), "['area-throwaway-report'] False", shown.stderr)

    def test_compare_picks_reads_both_new_areas(self) -> None:
        shown = self.run_copy('import importlib.util, sys; sys.path.insert(0, "scripts/ci"); '
                              'spec = importlib.util.spec_from_file_location("compare_picks", "scripts/ci/compare-picks.py"); '
                              'module = importlib.util.module_from_spec(spec); sys.modules[spec.name] = module; spec.loader.exec_module(module); '
                              'print(module.AREA_JOBS["throwaway"], module.AREA_JOBS["throwaway-report"], list(module.AREA_JOBS)[6:8])')
        self.assertEqual(shown.stdout.strip(), "('throwaway',) ('throwaway-report',) ['throwaway', 'throwaway-report']", shown.stderr)

    def test_a_workflow_the_reader_refuses_stops_the_verdict(self) -> None:
        broken = self.root / '.github' / 'workflows' / 'pr.yml'
        kept = broken.read_text()
        try:
            broken.write_text(kept.replace("if: needs.changes.outputs.throwaway == 'true'", 'if: always()'))
            result = self.verdict('success')
            self.assertNotEqual(result.returncode, 0)
            self.assertIn('area-throwaway does not run on one area', result.stderr)
        finally:
            broken.write_text(kept)


if __name__ == '__main__':
    unittest.main()
