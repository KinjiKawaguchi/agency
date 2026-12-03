"""Every test of scripts/test runs in CI through one discovery step (agency#1893).

A test that discovery does not load is a test nobody runs and CI stays green: a file whose name or folder discovery does not match, a class
that is no test case, a test class inside another class, a function at module level. Each test written as `test_*` (async ones too) is
compared, as (module, class, name), with the tests discovery loads. A step that runs only some of the files lets a new one be forgotten, so
the one step that runs them all is pinned too.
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


# A test as written or as loaded: the module, the class it belongs to (None at module level, where discovery loads nothing) and its name.
Test = tuple[str, 'str | None', str]


def module_name(directory: Path, path: Path) -> str:
    return path.relative_to(directory).with_suffix('').as_posix().replace('/', '.')


def written_tests(directory: Path, path: Path) -> set[Test]:
    """Every function or method named `test_*` of the file, async ones included, with the class it is written in."""
    module, tests = module_name(directory, path), set()

    def visit(body: list[ast.stmt], owner: str | None) -> None:
        for node in body:
            if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)) and node.name.startswith('test_'):
                tests.add((module, owner, node.name))
            elif isinstance(node, ast.ClassDef):
                visit(node.body, f'{owner}.{node.name}' if owner else node.name)

    visit(ast.parse(path.read_text()).body, None)
    return tests


def loaded_tests(directory: Path) -> set[Test]:
    """The tests `unittest discover -s <directory>` loads, with its default pattern: each one under the class it is loaded for and under
    every class that class inherits it from (a test written in a mixin runs through the test cases that use it)."""
    found: set[Test] = set()

    def walk(suite: unittest.TestSuite) -> None:
        for item in suite:
            if isinstance(item, unittest.TestSuite):
                walk(item)
                continue
            method = getattr(item, '_testMethodName', None)
            found.update((owner.__module__, owner.__qualname__, method) for owner in type(item).__mro__)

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


def missed_tests(directory: Path) -> list[str]:
    """The tests written under the directory that discovery does not load, as `path::Class.test_name` (no class: `path::test_name`)."""
    loaded = loaded_tests(directory)
    return sorted(
        f"{path.relative_to(directory)}::{owner + '.' if owner else ''}{name}"
        for path in directory.rglob('*.py')
        for module, owner, name in written_tests(directory, path)
        if (module, owner, name) not in loaded
    )


def missed(directory: Path) -> list[str]:
    """The files under the directory that hold a test discovery does not load, as paths below it."""
    return sorted({entry.split('::')[0] for entry in missed_tests(directory)})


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

    def test_an_async_test_in_a_misnamed_file_is_missed(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            directory = Path(folder)
            write(directory, 'checks.py', 'import unittest\n\nclass A(unittest.IsolatedAsyncioTestCase):\n    async def test_a(self):\n        pass\n')
            self.assertEqual(missed_tests(directory), ['checks.py::A.test_a'])

    def test_a_class_that_is_no_test_case_is_missed_though_another_class_of_its_module_runs(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            directory = Path(folder)
            write(directory, 'test_found.py', CASE + '\n\nclass B:\n    def test_b(self):\n        assert False\n')
            self.assertEqual(missed_tests(directory), ['test_found.py::B.test_b'])

    def test_a_test_class_inside_another_class_is_missed(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            directory = Path(folder)
            write(directory, 'test_found.py', CASE + '\n\nclass Outer:\n    class Inner(unittest.TestCase):\n        def test_c(self):\n            pass\n')
            self.assertEqual(missed_tests(directory), ['test_found.py::Outer.Inner.test_c'])

    def test_a_function_at_module_level_is_missed_because_discovery_loads_none(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            directory = Path(folder)
            write(directory, 'test_found.py', CASE + '\n\ndef test_loose():\n    assert False\n')
            self.assertEqual(missed_tests(directory), ['test_found.py::test_loose'])

    def test_a_test_written_in_a_mixin_is_not_missed_when_a_test_case_runs_it(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            directory = Path(folder)
            write(directory, 'test_found.py', 'import unittest\n\nclass Shared:\n    def test_shared(self):\n        pass\n\n'
                                              'class Uses(Shared, unittest.TestCase):\n    pass\n')
            self.assertEqual(missed_tests(directory), [])

    def test_a_test_written_in_a_mixin_inside_a_class_is_not_missed_when_a_test_case_runs_it(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            directory = Path(folder)
            write(directory, 'test_found.py', 'import unittest\n\nclass Holder:\n    class Shared:\n        def test_shared(self):\n            pass\n\n'
                                              'class Uses(Holder.Shared, unittest.TestCase):\n    pass\n')
            self.assertEqual(missed_tests(directory), [])

    def test_a_mixin_that_no_test_case_uses_is_missed(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            directory = Path(folder)
            write(directory, 'test_found.py', CASE + '\n\nclass Shared:\n    def test_shared(self):\n        pass\n')
            self.assertEqual(missed_tests(directory), ['test_found.py::Shared.test_shared'])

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
