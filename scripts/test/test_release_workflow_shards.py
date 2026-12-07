"""scripts/test/release-workflow.sh runs in shares (agency#2526): the shares together run every case once, none twice and none not at all."""

from __future__ import annotations

import os
import re
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SCRIPT = ROOT / 'scripts' / 'test' / 'release-workflow.sh'

# A statement that makes a case: written outside `if mine; then` ... `fi` and outside a function (which `spawn` runs), it would run in every share.
CASE_STATEMENT = re.compile(r'^\s*(fresh_root[; ]|run(?:$|;)|\[ "\$status"|case "\$output")')
UNSPAWNED_BROKEN = re.compile(r'^\s*broken ')
FUNCTION_START = re.compile(r'^[A-Za-z_]+\(\) \{')


def numbers(share: str, script: Path = SCRIPT) -> list[int]:
    """The numbers of the cases the share has, as the script lists them without running any."""
    with tempfile.TemporaryDirectory() as work:
        listed = Path(work) / 'list'
        env = {**os.environ, 'RELEASE_WORKFLOW_SHARD': share, 'RELEASE_WORKFLOW_LIST': str(listed)}
        subprocess.run(['bash', str(script)], cwd=ROOT, env=env, check=True, capture_output=True)
        return [int(line) for line in listed.read_text().split()]


def ungated(text: str) -> list[str]:
    """The lines of the script that make a case outside `spawn`, `if mine; then` and a function."""
    found: list[str] = []
    in_gate = in_function = False
    for line in text.splitlines():
        if line == 'if mine; then':
            in_gate = True
        elif line == 'fi':
            in_gate = False
        elif FUNCTION_START.match(line):
            in_function = True
        elif line == '}':
            in_function = False
        elif UNSPAWNED_BROKEN.match(line) or (CASE_STATEMENT.match(line) and not in_gate and not in_function):
            found.append(line)
    return found


class TheSharesTogetherAreTheWholeSet(unittest.TestCase):
    def test_the_cases_are_all_numbered_and_there_are_many(self) -> None:
        every = numbers('1/1')
        self.assertEqual(every, list(range(len(every))), 'a case is numbered once, in order')
        self.assertGreater(len(every), 200, 'the cases the script has are counted, not a few')

    def test_shares_of_any_size_are_disjoint_and_cover_every_case(self) -> None:
        every = numbers('1/1')
        for count in (2, 3, 5):
            with self.subTest(shares=count):
                shares = [numbers(f'{index}/{count}') for index in range(1, count + 1)]
                self.assertTrue(all(shares), 'no share is empty')
                self.assertEqual(sum(len(share) for share in shares), len(every), 'no case is in two shares')
                self.assertEqual(sorted(number for share in shares for number in share), every, 'no case is left out')

    def test_the_two_shares_of_the_workflow_are_about_the_same_size(self) -> None:
        first, second = numbers('1/2'), numbers('2/2')
        self.assertLessEqual(abs(len(first) - len(second)), 1)

    def test_a_share_that_is_not_there_is_refused(self) -> None:
        for share in ('0/2', '3/2', 'x', '1/', '1/0'):
            with self.subTest(share=share):
                run = subprocess.run(['bash', str(SCRIPT)], cwd=ROOT, env={**os.environ, 'RELEASE_WORKFLOW_SHARD': share}, capture_output=True, text=True)
                self.assertEqual(run.returncode, 2, run.stdout + run.stderr)


class ACaseIsInExactlyOneShare(unittest.TestCase):
    def test_every_case_of_the_script_is_spawned_or_gated(self) -> None:
        self.assertEqual(ungated(SCRIPT.read_text()), [], 'a case written outside `spawn` and `if mine; then` runs in every share')

    def test_a_case_written_outside_the_gate_is_found(self) -> None:
        text = SCRIPT.read_text()
        self.assertEqual(len(ungated(text + '\nfresh_root; run\n')), 1)
        self.assertEqual(len(ungated(text + '\nbroken "x" release-sbom.yml "s|a|b|" "y"\n')), 1)
        self.assertEqual(len(ungated(text + '\n[ "$status" -eq 0 ] || fail "x"\n')), 1)

    def test_a_case_added_inside_the_gate_is_counted_and_in_one_share_only(self) -> None:
        text = SCRIPT.read_text()
        added = text.replace('\nwait\n', '\nif mine; then\n  fresh_root; run\nfi\nspawn broken "x" release-sbom.yml "s|a|b|" "y"\nwait\n', 1)
        self.assertNotEqual(added, text)
        self.assertEqual(ungated(added), [])
        copy = ROOT / 'scripts' / 'test' / f'.release-workflow-added-{os.getpid()}.sh'
        try:
            copy.write_text(added)
            every = numbers('1/1', copy)
            shares = [numbers(f'{index}/2', copy) for index in (1, 2)]
        finally:
            copy.unlink(missing_ok=True)
        self.assertEqual(len(every), len(numbers('1/1')) + 2, 'the two cases that were added are counted')
        self.assertEqual(sorted(shares[0] + shares[1]), every)


if __name__ == '__main__':
    unittest.main()
