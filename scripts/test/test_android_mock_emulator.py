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
  *'iptables -t nat -nvxL OUTPUT'*) # the counter before the measurement, and after it
    packets=0
    if [[ -e "$STAND_IN_STATE/measured" ]]; then packets="$PACKETS_SENT"; fi
    echo "       $packets        0 REDIRECT   17   --  *      *       0.0.0.0/0            0.0.0.0/0            udp dpt:53 redir ports 5301"
    ;;
  *'dumpsys network_stack'*) echo 'the addresses, the routes and the network stack' ;;
  'logcat -d') printf '%s' "$DEVICE_LOG" ;;
  'shell am instrument '*measureWhatAPageCanReach*)
    touch "$STAND_IN_STATE/measured"
    if [[ "$LOOKUP_COMES" == 1 ]]; then echo 'OK (1 test)'; else echo "the test's resolver on UDP port 5301 received no device DNS lookup for x in 10s"; fi
    ;;
  'shell am instrument '*DiscardedRunsTest*) echo 'OK (12 tests)' ;;
  'shell am instrument '*SinksPortsTest*) echo 'OK (3 tests)' ;;
  'shell am instrument '*NameSinkTest*) echo 'OK (5 tests)' ;;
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
        self, *, root_always_closed: bool = False, redirect_verifies: bool = True, lookup_comes: bool = True, packets_sent: int = 0, device_log: str = '',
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
                    'DEVICE_LOG': device_log,
                    'LOOKUP_COMES': str(int(lookup_comes)),
                    'PACKETS_SENT': str(packets_sent),
                    'MOCK_TESTS_BUILT_FILE': '',
                    'REDIRECT_VERIFIES': str(int(redirect_verifies)),
                    'ROOT_ALWAYS_CLOSED': str(int(root_always_closed)),
                    'STAND_IN_STATE': str(state),
                },
            )
            self.kept = {path.name: path.read_text() for path in (state / 'output/mock-runtime').glob('*.txt')}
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

    UNREACHABLE = '01-01 10:00:00.000   354  4447 I resolv  : res_nsend: used send_dg 0 terrno: 101\n'

    def test_a_lookup_that_the_device_could_not_send_is_said_to_be_lost(self) -> None:
        result, _ = self.run_emulator(lookup_comes=False, device_log=self.UNREACHABLE * 3)
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn("The lookup was lost, not late: the device had no way out (3 lookups ended with 'network is unreachable') and sent none", result.stderr)

    def test_a_device_that_sent_lookups_leaves_it_to_the_test_whether_its_own_came_late(self) -> None:
        for log in ('', self.UNREACHABLE):
            with self.subTest(log=log):
                result, _ = self.run_emulator(lookup_comes=False, packets_sent=4, device_log=log)
                self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
                self.assertIn('The device sent lookups (4 packets were redirected', result.stderr)
                self.assertNotIn('lost', result.stderr)

    def test_a_device_that_sent_nothing_and_named_no_reason_is_not_explained(self) -> None:
        result, _ = self.run_emulator(lookup_comes=False, device_log=self.UNREACHABLE.replace('101', '110'))
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn('The device sent no lookup, and its log does not say why', result.stderr)

    def test_nothing_is_said_of_a_lookup_that_came_or_was_never_asked_for(self) -> None:
        for name, asked in (('it came', {}), ('never asked', {'redirect_verifies': False})):
            with self.subTest(name):
                result, _ = self.run_emulator(device_log=self.UNREACHABLE, **asked)
                self.assertNotIn('The device', result.stderr)
                self.assertNotIn('The lookup', result.stderr)

    def test_the_devices_network_is_kept_before_and_after_the_measurement(self) -> None:
        _, calls = self.run_emulator(lookup_comes=False)
        measure = next(index for index, call in enumerate(calls) if REACH_TEST in call)
        kept = [index for index, call in enumerate(calls) if 'dumpsys network_stack' in call]
        self.assertEqual([index < measure for index in kept], [True, False])
        for when in ('before', 'after'):
            self.assertIn('the routes', self.kept[f'device-network-{when}.txt'])


if __name__ == '__main__':
    unittest.main()
