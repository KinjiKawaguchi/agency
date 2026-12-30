"""run-load-reading.sh: the load test is read beside a neighbour that is at work until it ends."""

from __future__ import annotations

import os
import signal
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SCRIPT = ROOT / 'scripts' / 'ci' / 'run-load-reading.sh'

# `npm` and `npx` as stubs. The process of the load test (port 4500) waits until its neighbour has begun, and writes the reading; the neighbour (4501) works on until it is stopped, or ends at once.
NPM = '#!/bin/bash\necho "$*" >> "$STUB_LOG/npm"\nexit "${STUB_BUILD_CODE:-0}"\n'
NPX = """#!/bin/bash
printf '%s\\n' "$AGENCY_E2E_PORT|$E2E_REPORT_DIR|$*" >> "$STUB_LOG/npx"
if [ "$AGENCY_E2E_PORT" = 4501 ]; then
  [ -n "${STUB_DEAF:-}" ] && trap '' INT
  [ -n "${STUB_SHORT:-}${STUB_DEAF:-}" ] || trap 'echo stopped > "$STUB_LOG/stopped"; exit 130' INT
  touch "$STUB_LOG/begun"
  [ -n "${STUB_SHORT:-}" ] && exit 0
  while true; do sleep 0.05; done
fi
while [ ! -e "$STUB_LOG/begun" ]; do sleep 0.05; done
[ -n "${STUB_SHORT:-}" ] && sleep 0.5
echo '{}' > "$LOAD_READING"
exit "${STUB_CODE:-0}"
"""


class AReading(unittest.TestCase):
    def take(self, **stubs: str) -> tuple[subprocess.CompletedProcess[str], dict[str, str]]:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / 'bin').mkdir()
            (root / 'log').mkdir()
            for name, text in (('npm', NPM), ('npx', NPX)):
                (root / 'bin' / name).write_text(text)
                (root / 'bin' / name).chmod(0o755)
            environment = {**os.environ, 'PATH': f'{root / "bin"}:{os.environ["PATH"]}', 'STUB_LOG': str(root / 'log'), 'AGENCY_E2E_PORT': '4500', 'LOAD_READING': str(root / 'log' / 'reading'), **stubs}
            done = subprocess.run([str(SCRIPT)], capture_output=True, text=True, env=environment, check=False, timeout=30,
                                  # A shell that started the tests in its background has them ignore the signal, and the stub could not hear it either.
                                  preexec_fn=lambda: signal.signal(signal.SIGINT, signal.SIG_DFL))
            return done, {path.name: path.read_text() for path in (root / 'log').iterdir()}

    def filters(self, process: str) -> list[str]:
        return subprocess.run([sys.executable, '-I', '-B', str(ROOT / 'scripts' / 'ci' / 'judge_load.py'), 'files', process], capture_output=True, text=True, check=True).stdout.split()

    def test_the_two_processes_run_the_files_of_a_reading_and_the_neighbour_is_stopped_after_the_load_test(self) -> None:
        done, log = self.take()
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertEqual(log['npm'], 'run build\n')
        ran = {line.split('|')[0]: line.split('|', 2)[1:] for line in log['npx'].splitlines()}
        self.assertEqual(ran['4500'], ['e2e-report-1', ' '.join(['playwright test --output e2e-results-1', *self.filters('1')])])
        self.assertEqual(ran['4501'], ['e2e-report-2', ' '.join(['playwright test --output e2e-results-2', *self.filters('2')])])
        self.assertIn('reading', log)
        self.assertEqual(log['stopped'], 'stopped\n')

    def test_the_code_is_the_one_of_the_process_that_holds_the_load_test(self) -> None:
        done, log = self.take(STUB_CODE='7')
        self.assertEqual(done.returncode, 7)
        self.assertIn('stopped', log)

    def test_a_neighbour_that_ends_too_soon_leaves_no_reading(self) -> None:
        done, log = self.take(STUB_SHORT='1')
        self.assertEqual(done.returncode, 1)
        self.assertNotIn('reading', log)

    def test_a_neighbour_that_does_not_hear_the_signal_is_ended_all_the_same_and_the_reading_stays(self) -> None:
        done, log = self.take(STUB_DEAF='1')
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertIn('reading', log)
        self.assertNotIn('stopped', log)

    def test_a_client_that_does_not_build_leaves_no_reading_and_runs_no_test(self) -> None:
        done, log = self.take(STUB_BUILD_CODE='3')
        self.assertEqual((done.returncode, sorted(log)), (1, ['npm']))


if __name__ == '__main__':
    unittest.main()
