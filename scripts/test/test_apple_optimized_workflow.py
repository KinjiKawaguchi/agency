"""The optimizer's build of the iPhone package's tests runs after a push to main, never on a pull request or a train (apple.yml runs the debug build)."""

from __future__ import annotations

import unittest
from pathlib import Path

import yaml

WORKFLOWS = Path(__file__).resolve().parents[2] / '.github' / 'workflows'
START = 'bash apple/scripts/swift-container.sh start'
OPTIMIZED = 'swift test -c release -Xswiftc -enable-testing'


def load(name: str) -> dict:
    return yaml.safe_load((WORKFLOWS / name).read_text())


def triggers(document: dict) -> dict:
    return document.get('on', document.get(True))


def commands(job: dict) -> list[str]:
    return [step['run'].strip() for step in job['steps'] if 'run' in step]


class ThePullRequestRunsTheDebugBuildOnly(unittest.TestCase):
    def test_the_package_job_of_apple_yml_runs_one_swift_test_and_not_the_optimized_one(self) -> None:
        found = commands(load('apple.yml')['jobs']['apple-package'])
        self.assertEqual([command for command in found if 'swift test' in command], ['swift test'])
        self.assertNotIn('-c release', ' '.join(found))

    def test_the_size_of_the_fuzz_is_chosen_before_swift_test_from_the_event_and_the_base_of_the_pull_request(self) -> None:
        steps = load('apple.yml')['jobs']['apple-package']['steps']
        index = next(i for i, step in enumerate(steps) if 'fuzz-size.sh' in step.get('run', ''))
        self.assertLess(index, next(i for i, step in enumerate(steps) if step.get('run', '').strip() == 'swift test'))
        self.assertEqual(steps[index]['env'], {'EVENT': '${{ github.event_name }}', 'BASE': '${{ github.event.pull_request.base.sha }}'})
        self.assertIn('>> "$GITHUB_ENV"', steps[index]['run'])
        self.assertIn('|| echo', steps[index]['run'], 'a script that fails leaves the whole fuzz, not a failed job and not a smoke')
        self.assertEqual(steps[index]['working-directory'], '.', 'the script reads paths of the repository')

    def test_the_optimized_build_sets_no_size_for_the_fuzz_so_it_runs_all_of_it(self) -> None:
        text = (WORKFLOWS / 'apple-optimized.yml').read_text()
        self.assertNotIn('AGENCY_FUZZ', text)
        self.assertNotIn('fuzz-size', text)

    def test_no_job_called_from_a_pull_request_runs_the_optimized_build(self) -> None:
        for path in sorted(WORKFLOWS.glob('*.yml')):
            if path.name == 'apple-optimized.yml':
                continue
            with self.subTest(path.name):
                self.assertNotIn('-c release -Xswiftc -enable-testing', path.read_text())


class TheOptimizedBuildRunsAfterAPushToMain(unittest.TestCase):
    def test_it_runs_the_optimized_command_on_push_to_main_each_night_and_by_hand_only(self) -> None:
        on = triggers(load('apple-optimized.yml'))
        self.assertEqual(sorted(on), ['push', 'schedule', 'workflow_dispatch'])
        self.assertEqual(on['push']['branches'], ['main'])
        self.assertIn('apple/**', on['push']['paths'])
        self.assertIn('testdata/**', on['push']['paths'])
        self.assertIn('web/src/i18n/**', on['push']['paths'])
        self.assertEqual(commands(load('apple-optimized.yml')['jobs']['optimized']), [START, OPTIMIZED])

    def test_the_package_is_tested_in_the_same_container_and_directory_as_the_debug_build(self) -> None:
        optimized = load('apple-optimized.yml')['jobs']['optimized']
        debug = load('apple.yml')['jobs']['apple-package']
        for key in ('env', 'defaults'):
            self.assertEqual(optimized[key], debug[key])

    def test_a_failure_on_main_opens_an_issue_with_no_other_permission_and_a_run_of_a_branch_does_not(self) -> None:
        report = load('apple-optimized.yml')['jobs']['report']
        self.assertEqual(report['needs'], 'optimized')
        self.assertEqual(report['if'], "failure() && github.ref == 'refs/heads/main'")
        self.assertEqual(report['permissions'], {'issues': 'write'})
        self.assertEqual(load('apple-optimized.yml')['permissions'], {'contents': 'read'})
        self.assertIn('--label area:apple', report['steps'][0]['run'])

    def test_a_push_to_main_is_cancelled_by_a_newer_one_and_nothing_else_is(self) -> None:
        # scripts/test/test_workflow_concurrency.py evaluates the group for each event: this pins that the group is not the commit's after a push to main.
        block = load('apple-optimized.yml')['concurrency']
        self.assertIn("'main'", block['group'])
        self.assertIn('github.sha', block['group'])
        self.assertIn("github.ref == 'refs/heads/main'", block['cancel-in-progress'])


if __name__ == '__main__':
    unittest.main()
