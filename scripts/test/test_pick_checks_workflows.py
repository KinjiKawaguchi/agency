"""A change to a file an area's workflow runs selects that area (agency#1894).

The paths are read from the workflow files: a script that `rust.yml` runs and that no rule of pick-checks.py gives to `rust` would pass a pull request
without the area that runs it, and the one check `pr-result` stands for would be green over a tree its own job would have found red.
"""

from __future__ import annotations

import importlib.util
import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
WORKFLOWS = ROOT / '.github' / 'workflows'
spec = importlib.util.spec_from_file_location('pick_checks', ROOT / 'scripts' / 'ci' / 'pick-checks.py')
PICK = importlib.util.module_from_spec(spec)
spec.loader.exec_module(PICK)

# A path of the repository in a workflow's text: folders, then a name with an extension a step runs or reads.
FILE = re.compile(r'(?<![\w/.$-])(?:[A-Za-z0-9_.-]+/)+[A-Za-z0-9_.-]+\.(?:sh|py|mjs|js|json|toml)\b')


def files_named_by(text: str, root: Path) -> list[str]:
    """The files of the repository that a workflow's text names (a URL, a path that is not there, a path under another expression are not)."""
    return sorted({name for name in FILE.findall(text) if (root / name).is_file()})


def not_selected(area: str, text: str, root: Path) -> list[str]:
    return [f'{name} selects {sorted(PICK.areas_of(name)[0])}' for name in files_named_by(text, root) if area not in PICK.areas_of(name)[0]]


class WorkflowsAreaFiles(unittest.TestCase):
    def test_every_file_a_workflow_of_an_area_names_selects_that_area(self) -> None:
        checked = 0
        for area in PICK.AREAS:
            workflow = WORKFLOWS / f'{area}.yml'
            if not workflow.exists():
                continue
            checked += 1
            with self.subTest(area=area):
                self.assertEqual(not_selected(area, workflow.read_text(), ROOT), [], f'{workflow.name} runs a file that does not select {area}')
        self.assertGreaterEqual(checked, 5, 'the areas that have a workflow of their name')

    def test_what_a_workflow_names_is_read_from_its_text_and_a_miss_is_found(self) -> None:
        text = 'run: scripts/ci/pick-checks.py\nrun: web/src/app/shell.ts\nrun: https://example.com/a/b.sh\nrun: scripts/none/missing.sh\n'
        self.assertEqual(files_named_by(text, ROOT), ['scripts/ci/pick-checks.py'])
        self.assertEqual(not_selected('rust', 'run: scripts/check-bindings.sh', ROOT), [])
        self.assertEqual(not_selected('web', 'run: scripts/check-bindings.sh', ROOT), ["scripts/check-bindings.sh selects ['repo', 'rust']"])


if __name__ == '__main__':
    unittest.main()
