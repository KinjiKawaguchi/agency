"""scripts/ci/check-e2e-screenshots.sh: a screenshot taken outside the switch fails the end-to-end area (agency#2400)."""

import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / 'ci' / 'check-e2e-screenshots.sh'
FOLDERS = ('e2e', 'e2e-browsers', 'e2e-nodes')


def run(files: dict[str, str]) -> subprocess.CompletedProcess:
    with tempfile.TemporaryDirectory() as root:
        for folder in FOLDERS:
            Path(root, 'web', folder).mkdir(parents=True)
        for name, text in files.items():
            Path(root, 'web', name).write_text(text)
        return subprocess.run(['bash', str(SCRIPT), root], capture_output=True, text=True, check=False)


class TheScreenshotsOfTheEndToEndRuns(unittest.TestCase):
    def test_tests_that_take_none_by_a_call_of_their_own_pass(self):
        done = run({'e2e/a.spec.ts': "await screenshot(page, { path: 'a.png' })\n", 'e2e/helpers.ts': 'export const screenshot = (t) => t.screenshot({})\n'})
        self.assertEqual((done.returncode, done.stdout), (0, ''))

    def test_a_call_of_the_page_or_a_locator_fails_in_each_folder_and_names_the_line(self):
        for folder in FOLDERS:
            with self.subTest(folder):
                done = run({f'{folder}/a.spec.ts': "await page.goto('/')\nawait page.screenshot({ path: 'a.png' })\n"})
                self.assertEqual(done.returncode, 1)
                self.assertIn(f'web/{folder}/a.spec.ts:2:', done.stdout)

    def test_a_folder_that_is_not_there_fails_instead_of_passing_with_nothing_read(self):
        with tempfile.TemporaryDirectory() as root:
            Path(root, 'web', 'e2e').mkdir(parents=True)
            done = subprocess.run(['bash', str(SCRIPT), root], capture_output=True, text=True, check=False)
        self.assertNotEqual(done.returncode, 0)

    def test_the_repository_holds_no_such_call(self):
        done = subprocess.run(['bash', str(SCRIPT), str(SCRIPT.parents[2])], capture_output=True, text=True, check=False)
        self.assertEqual((done.returncode, done.stdout), (0, ''))


if __name__ == '__main__':
    unittest.main()
