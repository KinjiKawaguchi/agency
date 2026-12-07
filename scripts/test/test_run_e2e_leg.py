"""run-e2e-leg.sh: a leg of the browser tests runs in processes that share nothing, and fails when one of them does (agency#2400)."""

from __future__ import annotations

import json
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SCRIPT = ROOT / 'scripts' / 'ci' / 'run-e2e-leg.sh'

# `npm` and `npx` as stubs: npm records that the client was built; npx writes what a playwright process would have been given, and fails when asked to.
NPM = '#!/bin/bash\necho "$*" >> "$STUB_LOG/npm"\nexit "${STUB_BUILD_CODE:-0}"\n'
NPX = """#!/bin/bash
printf '%s\\n' "$AGENCY_E2E_PORT|$E2E_REPORT_DIR|$*" >> "$STUB_LOG/npx"
[ "$AGENCY_E2E_PORT" = "${STUB_FAIL_PORT:-}" ] && exit "${STUB_FAIL_CODE:-1}"
exit 0
"""


class TheLegRunsInProcesses(unittest.TestCase):
    def run_leg(self, *arguments: str, fail_port: str = '', code: str = '1', build_code: str = '0') -> tuple[subprocess.CompletedProcess[str], list[list[str]], list[str]]:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / 'bin').mkdir()
            for name, text in (('npm', NPM), ('npx', NPX)):
                (root / 'bin' / name).write_text(text)
                (root / 'bin' / name).chmod(0o755)
            (root / 'log').mkdir()
            environment = {**os.environ, 'PATH': f'{root / "bin"}:{os.environ["PATH"]}', 'STUB_LOG': str(root / 'log'), 'STUB_FAIL_PORT': fail_port, 'STUB_FAIL_CODE': code, 'STUB_BUILD_CODE': build_code, 'AGENCY_E2E_PORT': '4500'}
            done = subprocess.run([str(SCRIPT), *arguments], capture_output=True, text=True, env=environment, check=False)
            npx = sorted((root / 'log' / 'npx').read_text().splitlines()) if (root / 'log' / 'npx').exists() else []
            npm = (root / 'log' / 'npm').read_text().splitlines() if (root / 'log' / 'npm').exists() else []
            return done, [line.split('|', 2) for line in npx], npm

    def test_each_process_has_a_port_a_report_and_results_of_its_own_and_the_client_is_built_once(self) -> None:
        done, processes, builds = self.run_leg('2', '4', '2')
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertEqual(builds, ['run build'])
        self.assertEqual([(port, report) for port, report, _ in processes], [('4500', 'e2e-report-1'), ('4501', 'e2e-report-2')])
        self.assertEqual([arguments.split()[:3] for _, _, arguments in processes], [['playwright', 'test', '--output'], ['playwright', 'test', '--output']])
        self.assertEqual([arguments.split()[3] for _, _, arguments in processes], ['e2e-results-1', 'e2e-results-2'])

    def test_the_processes_of_all_the_legs_hold_every_test_file_once(self) -> None:
        files: list[str] = []
        for leg in range(1, 5):
            _, processes, _ = self.run_leg(str(leg), '4', '2')
            for _, _, arguments in processes:
                files += arguments.split()[4:]
        every = json.loads(subprocess.run(['python3', '-I', '-B', '-c', 'import json,sys;sys.path.insert(0,"scripts/ci");import importlib.util as u;s=u.spec_from_file_location("m","scripts/ci/e2e-shards.py");m=u.module_from_spec(s);s.loader.exec_module(m);print(json.dumps(sorted(m.filter_of(n) for n in m.test_files())))'], capture_output=True, text=True, cwd=ROOT, check=True).stdout)
        self.assertEqual(sorted(files), every)

    def test_a_process_that_fails_fails_the_leg_with_its_code_even_when_the_other_passes(self) -> None:
        for port in ('4500', '4501'):
            with self.subTest(failing=port):
                done, processes, _ = self.run_leg('1', '4', '2', fail_port=port, code='7')
                self.assertEqual(done.returncode, 7)
                self.assertEqual(len(processes), 2, 'the other process ran to its end')

    def test_a_client_that_does_not_build_fails_the_leg_before_any_test_runs(self) -> None:
        done, processes, builds = self.run_leg('1', '4', '2', build_code='3')
        self.assertEqual((done.returncode, processes, builds), (1, [], ['run build']))

    def test_the_arguments_are_checked(self) -> None:
        for arguments in ([], ['1', '4'], ['0', '4', '2'], ['5', '4', '2'], ['1', '4', 'x']):
            with self.subTest(arguments=arguments):
                self.assertEqual(self.run_leg(*arguments)[0].returncode, 2)


if __name__ == '__main__':
    unittest.main()
