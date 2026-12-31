"""Exercise the DNS redirect and page reach gate with a stand-in Android SDK."""
from __future__ import annotations

import os
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
EMULATOR = ROOT / 'android' / 'inbox' / 'tools' / 'mock-emulator.sh'
REACH_TEST = 'PageHostMeasurementTest#measureWhatAPageCanReach'
ROOT_FAILURE = 'Root adbd did not reconnect to the test emulator'
REDIRECT_FAILURE = 'The test emulator DNS redirect could not be verified: page reach was not measured'

FAKE_ADB = r'''#!/usr/bin/env bash
shift 2 # -P and the server port
if [[ "$1" == -s ]]; then shift 2; fi
printf '%s\n' "$*" >> "$STAND_IN_STATE/calls"
case "$*" in
  root)
    if [[ "$ROOT_ALWAYS_CLOSED" == 1 || ! -e "$STAND_IN_STATE/root-requested" ]]; then
      touch "$STAND_IN_STATE/root-requested"
      echo 'adb: unable to connect for root: closed' >&2
      exit 1
    fi
    touch "$STAND_IN_STATE/rooted"
    ;;
  'shell id -u')
    if [[ -e "$STAND_IN_STATE/rooted" ]]; then echo 0; else echo 2000; fi
    ;;
  'shell getprop sys.boot_completed') echo 1 ;;
  'shell iptables -t nat -C OUTPUT '*) [[ "$REDIRECT_VERIFIES" == 1 ]] ;;
  'shell am instrument '*DiscardedRunsTest*) echo 'OK (12 tests)' ;;
  'shell am instrument '*SinksPortsTest*) echo 'OK (3 tests)' ;;
  'shell am instrument '*NameSinkTest*) echo 'OK (4 tests)' ;;
  'shell am instrument '*StallTimerTest*) echo 'OK (5 tests)' ;;
  'shell am instrument '*) echo 'OK (1 test)' ;;
esac
'''


def write_executable(path: Path, script: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(script)
    path.chmod(0o755)


class MockEmulatorRedirect(unittest.TestCase):
    def run_emulator(
        self, *, root_always_closed: bool = False, redirect_verifies: bool = True
    ) -> tuple[subprocess.CompletedProcess[str], list[str]]:
        with tempfile.TemporaryDirectory() as tmp:
            state = Path(tmp)
            sdk = state / 'sdk'
            write_executable(sdk / 'platform-tools' / 'adb', FAKE_ADB)
            write_executable(sdk / 'cmdline-tools/latest/bin/avdmanager', '#!/usr/bin/env bash\ncat >/dev/null\n')
            write_executable(sdk / 'emulator/emulator', '#!/usr/bin/env bash\nexec sleep 10\n')
            # Advance the reconnect clock during a retry without waiting a real second.
            clock = state / 'clock.sh'
            clock.write_text('sleep() { SECONDS=$(( SECONDS + $1 )); }\n')
            result = subprocess.run(
                ['bash', str(EMULATOR)], capture_output=True, text=True, timeout=15,
                env={
                    **os.environ,
                    'ANDROID_HOME': str(sdk),
                    'ANDROID_OUTPUT_DIR': str(state / 'output'),
                    'BASH_ENV': str(clock),
                    'MOCK_TESTS_BUILT_FILE': '',
                    'REDIRECT_VERIFIES': str(int(redirect_verifies)),
                    'ROOT_ALWAYS_CLOSED': str(int(root_always_closed)),
                    'STAND_IN_STATE': str(state),
                },
            )
            return result, (state / 'calls').read_text().splitlines()

    def test_a_closed_root_request_reconnects_and_checks_the_uid_before_measuring(self) -> None:
        result, calls = self.run_emulator()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertEqual(result.stdout.count('adb: unable to connect for root: closed'), 1)
        root = calls.index('root')
        self.assertEqual(calls[root - 1:root + 5], [
            'connect 127.0.0.1:4731', 'root', 'shell id -u',
            'connect 127.0.0.1:4731', 'root', 'shell id -u',
        ])
        verify = next(index for index, call in enumerate(calls) if 'iptables -t nat -C OUTPUT' in call)
        measure = next(index for index, call in enumerate(calls) if REACH_TEST in call)
        self.assertLess(root + 4, verify)
        self.assertLess(verify, measure)

    def test_closed_root_requests_keep_the_failure_and_do_not_measure(self) -> None:
        result, calls = self.run_emulator(root_always_closed=True)
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn(ROOT_FAILURE, result.stdout)
        self.assertIn(REDIRECT_FAILURE, result.stderr)
        root_requests = calls.count('root')
        self.assertGreater(root_requests, 1)
        self.assertLessEqual(root_requests, 20)
        self.assertFalse(any('shell iptables -t nat -A OUTPUT' in call for call in calls), calls)
        self.assertFalse(any(REACH_TEST in call for call in calls), calls)

    def test_an_unverified_redirect_does_not_measure_even_after_root_reconnects(self) -> None:
        result, calls = self.run_emulator(redirect_verifies=False)
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn('Root adbd reconnected to the test emulator (uid 0)', result.stdout)
        self.assertIn(REDIRECT_FAILURE, result.stderr)
        self.assertTrue(any('iptables -t nat -C OUTPUT' in call for call in calls), calls)
        self.assertFalse(any(REACH_TEST in call for call in calls), calls)


if __name__ == '__main__':
    unittest.main()
