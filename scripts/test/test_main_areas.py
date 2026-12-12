"""The areas of main.yml and the jobs of pr.yml each stands for, read from the two workflows (agency#3722)."""

from __future__ import annotations

import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'scripts' / 'ci'))

import main_areas  # noqa: E402
import main_reuse  # noqa: E402
from pr_areas import WORKFLOWS, WorkflowError  # noqa: E402

# The `area-` jobs of pr.yml that no area of main.yml stands for, each with the reason main has none: a test holds that this is the whole list.
PR_ONLY = {
    'area-mutation-python': 'it judges the lines a pull request changes, and a push to main has none (mutation-nightly.yml judges main)',
    'area-mutation-client-protocol': 'it judges the lines a pull request changes, and a push to main has none (mutation-nightly.yml judges main)',
    'area-desktop-on-windows': 'a push to main that changes the desktop runs the Windows checks in desktop-windows.yml, which reports a failure as an issue',
    'area-desktop-on-windows-installer': 'a push to main that changes the desktop runs the installer check in desktop-windows.yml, which reports a failure as an issue',
}

REUSE = '''  reuse:
    runs-on: x
'''


def skip(area: str) -> str:
    return f"""  {area}:
    needs: reuse
    if: ${{{{ !cancelled() && !contains(fromJSON(needs.reuse.outputs.skip || '[]'), '{area}') }}}}
    uses: ./.github/workflows/{area}.yml
"""


def always(area: str) -> str:
    return f"""  {area}:
    uses: ./.github/workflows/{area}.yml
"""


def pr_job(name: str, workflow: str) -> str:
    return f"""  {name}:
    needs: changes
    if: needs.changes.outputs.x == 'true'
    uses: ./.github/workflows/{workflow}.yml
"""


def main_text(*jobs: str) -> str:
    return 'name: main\njobs:\n' + REUSE + ''.join(jobs)


def pr_text(*jobs: str) -> str:
    return 'name: pr\njobs:\n' + ''.join(jobs)


def read(main: str, pr: str):
    with tempfile.TemporaryDirectory() as directory:
        (Path(directory) / 'main.yml').write_text(main)
        (Path(directory) / 'pr.yml').write_text(pr)
        return main_areas.read_main_areas(Path(directory))


class TheShapes(unittest.TestCase):
    def test_an_area_with_the_skip_condition_is_skippable_and_one_without_is_not(self) -> None:
        areas = read(main_text(skip('rust'), always('repo')), pr_text(pr_job('area-rust', 'rust'), pr_job('area-repo', 'repo')))
        self.assertEqual((areas.skippable, areas.always), (('rust',), ('repo',)))

    def test_the_jobs_of_an_area_are_its_own_and_its_suffixed_ones_that_call_the_same_workflow(self) -> None:
        areas = read(main_text(skip('proofs-tla'), skip('desktop-words')),
                     pr_text(pr_job('area-proofs-tla', 'proofs-tla'), pr_job('area-proofs-tla-rules', 'proofs-tla'), pr_job('area-proofs-tla-other', 'something'),
                             pr_job('area-desktop-words', 'desktop-words')))
        self.assertEqual(areas.pr_jobs, {'proofs-tla': ('area-proofs-tla', 'area-proofs-tla-rules'), 'desktop-words': ('area-desktop-words',)})
        self.assertEqual(areas.pr_only, ('area-proofs-tla-other',))

    def test_a_job_whose_name_only_begins_with_the_area_is_not_a_part_of_it(self) -> None:
        areas = read(main_text(skip('rust')), pr_text(pr_job('area-rust', 'rust'), pr_job('area-rustic', 'rust')))
        self.assertEqual((areas.pr_jobs['rust'], areas.pr_only), (('area-rust',), ('area-rustic',)))

    def test_an_area_of_main_that_no_job_of_pr_yml_stands_for_is_an_error(self) -> None:
        with self.assertRaisesRegex(WorkflowError, 'the area rust calls rust.yml, which no job area-rust'):
            read(main_text(skip('rust')), pr_text(pr_job('area-web', 'web')))
        with self.assertRaisesRegex(WorkflowError, 'the area rust calls rust.yml'):
            read(main_text(skip('rust')), pr_text(pr_job('area-rust', 'other')))

    def test_a_job_of_main_with_another_condition_is_an_error(self) -> None:
        wrong_area = skip('rust').replace("'rust') }}", "'web') }}")
        with self.assertRaisesRegex(WorkflowError, r'main.yml:\d+: rust has a condition or a need'):
            read(main_text(wrong_area), pr_text(pr_job('area-rust', 'rust')))
        no_need = skip('rust').replace('    needs: reuse\n', '')
        with self.assertRaisesRegex(WorkflowError, 'rust has a condition or a need'):
            read(main_text(no_need), pr_text(pr_job('area-rust', 'rust')))
        only_a_need = always('rust').replace('    uses', '    needs: reuse\n    uses')
        with self.assertRaisesRegex(WorkflowError, 'rust has a condition or a need'):
            read(main_text(only_a_need), pr_text(pr_job('area-rust', 'rust')))
        with self.assertRaisesRegex(WorkflowError, 'does not call a workflow of this repository'):
            read(main_text('  rust:\n    uses: octo/actions/x.yml@v1\n'), pr_text(pr_job('area-rust', 'rust')))

    def test_an_error_names_the_line_of_the_job_it_is_about(self) -> None:
        # pr.yml: `area-rust:` is line 7, its first line of content (`needs`) is 8. main.yml: the job `rust:` is line 5, its `needs` 6, its `if` 7, its `uses` 8.
        pr = pr_text(pr_job('area-web', 'web'), "  area-rust:\n    needs: changes\n    if: needs.changes.outputs.x == 'true'\n")
        with self.assertRaisesRegex(WorkflowError, 'pr.yml:8: area-rust does not call a workflow'):
            read(main_text(skip('rust')), pr)
        wrong_area = skip('rust').replace("'rust') }}", "'web') }}")
        with self.assertRaisesRegex(WorkflowError, 'main.yml:7: rust has'):
            read(main_text(wrong_area), pr_text(pr_job('area-rust', 'rust')))
        only_a_need = always('rust').replace('    uses', '    needs: reuse\n    uses')
        with self.assertRaisesRegex(WorkflowError, 'main.yml:6: rust has'):
            read(main_text(only_a_need), pr_text(pr_job('area-rust', 'rust')))
        with self.assertRaisesRegex(WorkflowError, 'main.yml:7: rust does not call a workflow'):
            read(main_text('  rust:\n    runs-on: x\n    uses: octo/actions/x.yml@v1\n'), pr_text(pr_job('area-rust', 'rust')))


class TheWorkflowsOfThisRepository(unittest.TestCase):
    areas = main_areas.read_main_areas()

    def test_every_area_of_main_that_a_train_cannot_pass_has_its_reason_and_no_reason_is_left_over(self) -> None:
        self.assertEqual(set(main_reuse.NEVER_SKIPPED_REASONS), set(self.areas.always), 'an area of main.yml that always runs, and the reason it does')
        self.assertEqual(set(main_reuse.NEVER_SKIPPED), set(self.areas.always))
        self.assertEqual(set(main_reuse.SKIPPABLE) & set(main_reuse.NEVER_SKIPPED), set())

    def test_every_area_job_of_pr_yml_is_an_area_of_main_or_has_a_reason_it_is_not(self) -> None:
        self.assertEqual(set(self.areas.pr_only), set(PR_ONLY), 'an area of pr.yml that main.yml does not run, or an area of main.yml that lost its counterpart in pr.yml')

    def test_an_area_taken_out_of_one_workflow_is_seen(self) -> None:
        main, pr = (WORKFLOWS / 'main.yml').read_text(), (WORKFLOWS / 'pr.yml').read_text()
        without_tla = main.replace(block(main, 'proofs-tla'), '')
        self.assertNotEqual(without_tla, main)
        self.assertIn('area-proofs-tla-rules', read(without_tla, pr).pr_only, 'main.yml without the models: both of their jobs in pr.yml have no area of main')
        without_rules = pr.replace(block(pr, 'area-proofs-tla-rules'), '')
        self.assertNotEqual(without_rules, pr)
        self.assertEqual(read(main, without_rules).pr_jobs['proofs-tla'], ('area-proofs-tla',), 'pr.yml without the second job: main_reuse would stop asking for it')

    def test_the_jobs_main_reuse_asks_for_are_the_jobs_of_pr_yml(self) -> None:
        self.assertEqual(main_reuse.PR_JOBS_OF['proofs-tla'], ('area-proofs-tla', 'area-proofs-tla-rules'))
        self.assertEqual(main_reuse.PR_JOBS_OF['desktop-words'], ('area-desktop-words',))
        self.assertEqual(set(main_reuse.PR_JOBS_OF), set(self.areas.skippable) | set(self.areas.always))


def block(text: str, name: str) -> str:
    """The lines of one job of a workflow, from its name to the next job."""
    start = text.index(f'\n  {name}:\n') + 1
    following = text.find('\n  ', start + 1)
    while following != -1 and text[following + 3] in ' #\n':
        following = text.find('\n  ', following + 1)
    return text[start:following + 1 if following != -1 else len(text)]


if __name__ == '__main__':
    unittest.main()
