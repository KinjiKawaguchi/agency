"""pr.yml (agency#1894): pr-result passes only when every area a change can break has run."""

import importlib.util
import os
import pathlib
import re
import subprocess
import tempfile
import unittest

import yaml

ROOT = pathlib.Path(__file__).resolve().parents[2]
WORKFLOWS = ROOT / '.github' / 'workflows'
spec = importlib.util.spec_from_file_location('pick_checks', ROOT / 'scripts' / 'ci' / 'pick-checks.py')
pick_checks = importlib.util.module_from_spec(spec)
spec.loader.exec_module(pick_checks)

AREA_WORKFLOWS = {'rust': 'rust.yml', 'web': 'web.yml', 'e2e': 'e2e.yml', 'apple': 'apple.yml', 'workflows': 'workflows.yml'}
SCRIPT = re.compile(r'(?<![\w/.-])scripts/[A-Za-z0-9_./-]+\.(?:sh|py)\b')


class EveryScriptAnAreaRunsSelectsThatArea(unittest.TestCase):
    def test_a_change_to_a_script_an_area_runs_runs_that_area(self):
        missing = []
        for area, name in AREA_WORKFLOWS.items():
            for script in sorted(set(SCRIPT.findall((WORKFLOWS / name).read_text()))):
                selected, _ = pick_checks.areas_of(script)
                if area not in selected:
                    missing.append(f'{name} runs {script}, which selects {sorted(selected)}')
        self.assertEqual(missing, [])


class APullRequestMovedToAnotherBase(unittest.TestCase):
    def git(self, repo, *args):
        env = {**os.environ, 'GIT_AUTHOR_NAME': 'a', 'GIT_AUTHOR_EMAIL': 'a@example.com',
               'GIT_COMMITTER_NAME': 'a', 'GIT_COMMITTER_EMAIL': 'a@example.com', 'GIT_CONFIG_GLOBAL': os.devnull}
        return subprocess.run(['git', '-C', repo, *args], check=True, capture_output=True, text=True, env=env).stdout.strip()

    def commit(self, repo, path, text):
        file = pathlib.Path(repo, path)
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(text)
        self.git(repo, 'add', path)
        self.git(repo, 'commit', '-q', '-m', path)
        return self.git(repo, 'rev-parse', 'HEAD')

    def test_the_pick_depends_on_the_base_so_a_new_base_runs_the_pick_again(self):
        with tempfile.TemporaryDirectory() as repo:
            self.git(repo, 'init', '-q', '-b', 'main')
            main = self.commit(repo, 'README.md', 'a\n')
            other = self.commit(repo, 'crates/agency-core/src/untested.rs', 'fn x() {}\n')  # a branch other than main
            head = self.commit(repo, 'docs/note.md', 'b\n')
            against_other = pick_checks.pick(pick_checks.changed_paths(repo, other, head))[0]
            against_main = pick_checks.pick(pick_checks.changed_paths(repo, main, head))[0]
        self.assertFalse(against_other['rust'], 'opened against the other branch, the Rust change is not the pull request\'s')
        self.assertTrue(against_main['rust'], 'moved to main, the same head brings the Rust change')
        # A base change is the `edited` event; without it pr-result keeps the answer for the old base on the same head.
        trigger = yaml.safe_load((WORKFLOWS / 'pr.yml').read_text())[True]['pull_request'] or {}
        self.assertIn('edited', trigger.get('types', []), 'pr.yml does not run again when the pull request moves to another base')


if __name__ == '__main__':
    unittest.main()
