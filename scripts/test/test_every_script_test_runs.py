"""Every test of scripts/test runs in CI through one discovery step (agency#1893).

A test file that discovery does not find, because of its name or its folder, is a test nobody runs and CI stays green; and a step that runs
only some of the files lets a new one be forgotten. This file fails for the first, and pins the one step that makes the second impossible.
"""

from __future__ import annotations

import ast
import sys
import tempfile
import unittest
from pathlib import Path

import yaml

TEST_DIR = Path(__file__).resolve().parent
REPO_WORKFLOW = TEST_DIR.parents[1] / '.github' / 'workflows' / 'repo.yml'
DISCOVERY = 'python3 -I -B -m unittest discover -s scripts/test'
CLEAN_TREE_CHECK = 'Check that the tests left the tree as it was'


def holds_tests(path: Path) -> bool:
    """Whether the file defines a function or a method named like a test."""
    return any(isinstance(node, ast.FunctionDef) and node.name.startswith('test_') for node in ast.walk(ast.parse(path.read_text())))


def loaded_modules(directory: Path) -> set[str]:
    """The modules that `unittest discover -s <directory>` takes tests from, with its default pattern."""
    found: set[str] = set()

    def walk(suite: unittest.TestSuite) -> None:
        for item in suite:
            if isinstance(item, unittest.TestSuite):
                walk(item)
            else:
                found.add(type(item).__module__)

    # Discovery imports the files and puts the directory on the path; both are undone, so that a directory of this file's own tests that
    # holds a `test_found.py` does not collide with the next one's.
    modules, path = set(sys.modules), list(sys.path)
    try:
        walk(unittest.TestLoader().discover(str(directory), top_level_dir=str(directory)))
    finally:
        for name in set(sys.modules) - modules:
            del sys.modules[name]
        sys.path[:] = path
    return found


def missed(directory: Path) -> list[str]:
    """The Python files under the directory that hold tests and that discovery does not take them from, as paths below it."""
    loaded = loaded_modules(directory)
    return sorted(
        str(path.relative_to(directory))
        for path in directory.rglob('*.py')
        if holds_tests(path) and path.relative_to(directory).with_suffix('').as_posix().replace('/', '.') not in loaded
    )


def write(directory: Path, name: str, text: str) -> None:
    path = directory / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)


CASE = 'import unittest\n\nclass A(unittest.TestCase):\n    def test_a(self):\n        pass\n'


class DiscoveryMissesNothingTest(unittest.TestCase):
    def test_every_file_of_scripts_test_that_holds_tests_is_discovered(self) -> None:
        self.assertEqual(missed(TEST_DIR), [])

    def test_a_file_whose_name_discovery_does_not_match_is_missed(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            directory = Path(folder)
            write(directory, 'test_found.py', CASE)
            write(directory, 'check_x.py', CASE)
            self.assertEqual(missed(directory), ['check_x.py'])

    def test_a_file_in_a_folder_discovery_does_not_enter_is_missed(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            directory = Path(folder)
            write(directory, 'sub/test_deep.py', CASE)
            self.assertEqual(missed(directory), ['sub/test_deep.py'])

    def test_a_function_named_like_a_test_in_a_misnamed_file_is_missed(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            directory = Path(folder)
            write(directory, 'checks.py', 'def test_x():\n    assert True\n')
            self.assertEqual(missed(directory), ['checks.py'])

    def test_a_file_in_a_package_discovery_enters_is_not_missed(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            directory = Path(folder)
            write(directory, 'sub/__init__.py', '')
            write(directory, 'sub/test_deep.py', CASE)
            self.assertEqual(missed(directory), [])

    def test_looking_leaves_the_modules_and_the_path_as_they_were(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            directory = Path(folder)
            write(directory, 'test_found.py', CASE)
            modules, path = set(sys.modules), list(sys.path)
            missed(directory)
            self.assertEqual((set(sys.modules), sys.path), (modules, path))

    def test_a_file_without_tests_is_not_missed(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            directory = Path(folder)
            write(directory, 'helpers.py', 'def helper():\n    return 1\n')
            write(directory, 'test_found.py', CASE)
            self.assertEqual(missed(directory), [])


class WorkflowRunsTheDiscoveryTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.steps = yaml.safe_load(REPO_WORKFLOW.read_text())['jobs']['linux-scripts']['steps']

    def runs(self) -> list[str]:
        return [step.get('run', '') for step in self.steps]

    def test_one_step_runs_every_test_with_the_default_pattern(self) -> None:
        self.assertEqual([run for run in self.runs() if run.strip() == DISCOVERY], [DISCOVERY])

    def test_no_step_runs_a_single_test_file_by_pattern(self) -> None:
        # A pattern (`-p`) names the files a step runs; the new file nobody adds a step for is the one never run.
        self.assertEqual([run for run in self.runs() if 'unittest discover' in run and run.strip() != DISCOVERY], [])

    def test_the_discovery_comes_before_the_check_that_the_tests_left_the_tree_as_it_was(self) -> None:
        names = [step.get('name') for step in self.steps]
        self.assertLess(self.runs().index(DISCOVERY), names.index(CLEAN_TREE_CHECK))


if __name__ == '__main__':
    unittest.main()
