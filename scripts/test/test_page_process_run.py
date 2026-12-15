"""The parts of scripts/ci/page_process.py that touch the machine: the process table, a live pid, the probe's process, and a whole run (apple-page-tests.yml, agency#4111)."""

from __future__ import annotations

import importlib.util
import io
import subprocess
import sys
import unittest
import unittest.mock
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def load():
    spec = importlib.util.spec_from_file_location('page_process', ROOT / 'scripts' / 'ci' / 'page_process.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


CHECK = load()


class Clock:
    def __init__(self) -> None:
        self.now = 0.0

    def __call__(self) -> float:
        return self.now

    def sleep(self, seconds: float) -> None:
        self.now += seconds


WEB = '/S/L/F/WebKit.framework/XPCServices/com.apple.WebKit.WebContent.xpc/Contents/MacOS/com.apple.WebKit.WebContent'


class ProcessExists(unittest.TestCase):
    def test_a_live_process_exists_and_is_not_touched_by_the_check(self):
        child = subprocess.Popen(['sleep', '30'])
        try:
            self.assertTrue(CHECK.process_exists(child.pid))
            self.assertIsNone(child.poll(), 'asking whether a process exists leaves it running')
        finally:
            child.kill()
            child.wait()

    def test_a_process_that_is_gone_does_not_exist(self):
        child = subprocess.Popen(['true'])
        child.wait()
        self.assertFalse(CHECK.process_exists(child.pid))

    def test_a_process_one_may_not_signal_still_exists(self):
        with unittest.mock.patch.object(CHECK.os, 'kill', side_effect=PermissionError):
            self.assertTrue(CHECK.process_exists(1))

    def test_the_signal_is_the_one_that_only_asks(self):
        with unittest.mock.patch.object(CHECK.os, 'kill') as kill:
            self.assertTrue(CHECK.process_exists(77))
        kill.assert_called_once_with(77, 0)


class TheMachine(unittest.TestCase):
    def test_the_listing_asks_ps_for_pid_the_column_and_the_command(self):
        with unittest.mock.patch.object(CHECK.subprocess, 'run', return_value=subprocess.CompletedProcess([], 0, stdout='listing')) as run:
            self.assertEqual(CHECK.ps_listing(), 'listing')
            self.assertEqual(CHECK.ps_listing('time'), 'listing')
        self.assertEqual(run.call_args_list[0].args[0], ['ps', '-ax', '-o', 'pid=,%cpu=,command='])
        self.assertEqual(run.call_args_list[1].args[0], ['ps', '-ax', '-o', 'pid=,time=,command='])
        self.assertTrue(run.call_args.kwargs['check'])

    def test_the_state_of_a_process_is_what_ps_says_and_not_listed_when_it_says_nothing(self):
        with unittest.mock.patch.object(CHECK.subprocess, 'run', return_value=subprocess.CompletedProcess([], 0, stdout='  Rs 1 00:15 21.4\n')) as run:
            self.assertEqual(CHECK.process_state(42), 'Rs 1 00:15 21.4')
        self.assertEqual(run.call_args.args[0], ['ps', '-o', 'stat=,ppid=,etime=,%cpu=', '-p', '42'])
        with unittest.mock.patch.object(CHECK.subprocess, 'run', return_value=subprocess.CompletedProcess([], 1, stdout='')):
            self.assertEqual(CHECK.process_state(42), 'not listed')

    def test_busy_now_is_what_each_process_used_between_two_listings(self):
        listings = iter([f'  7 0:10.00 {WEB}\n  8 0:01.00 {WEB}\n', f'  7 0:10.50 {WEB}\n  8 0:01.00 {WEB}\n'])
        clock = Clock()
        with unittest.mock.patch.object(CHECK, 'ps_listing', side_effect=lambda column='%cpu': next(listings)) as listing:
            found = CHECK.busy_now('mac', clock.sleep, 2.0)
        self.assertEqual(clock(), 2.0)
        self.assertEqual(found, {7: 25.0, 8: 0.0})
        self.assertEqual([call.args for call in listing.call_args_list], [('time',), ('time',)])

    def test_busy_now_names_the_web_commands_when_no_web_process_of_the_platform_is_listed_and_only_then(self):
        quiet = f'  7 0:10.00 /x/simruntime/WebContentExtension\n'
        out = io.StringIO()
        with unittest.mock.patch.object(CHECK, 'ps_listing', return_value=quiet), unittest.mock.patch.object(sys, 'stdout', out):
            CHECK.busy_now('mac', lambda seconds: None)
        self.assertIn('no web process of the platform was listed', out.getvalue())
        self.assertIn('7 ...', out.getvalue())
        listings = iter([f'  7 0:10.00 {WEB}\n', f'  7 0:11.00 {WEB}\n'])
        out = io.StringIO()
        with unittest.mock.patch.object(CHECK, 'ps_listing', side_effect=lambda column='%cpu': next(listings)), unittest.mock.patch.object(sys, 'stdout', out):
            CHECK.busy_now('mac', lambda seconds: None)
        self.assertEqual(out.getvalue(), '')

    def test_linger_says_how_long_the_process_stays_and_reports_its_state_every_five_seconds(self):
        clock = Clock()
        alive = iter([True] * 26 + [False])
        reports = []
        with unittest.mock.patch.object(CHECK, 'process_exists', side_effect=lambda pid: next(alive)), \
                unittest.mock.patch.object(CHECK, 'process_state', return_value='Rs'), \
                unittest.mock.patch.object(CHECK.time, 'monotonic', clock), unittest.mock.patch.object(CHECK.time, 'sleep', clock.sleep):
            seconds = CHECK.linger(9, 60.0, lambda at, state: reports.append((at, state)))
        self.assertEqual(seconds, 6.5)
        self.assertEqual(reports, [(0.0, 'Rs'), (5.0, 'Rs')])

    def test_linger_is_none_when_the_process_is_there_at_the_limit(self):
        clock = Clock()
        with unittest.mock.patch.object(CHECK, 'process_exists', return_value=True), unittest.mock.patch.object(CHECK, 'process_state', return_value='Rs'), \
                unittest.mock.patch.object(CHECK.time, 'monotonic', clock), unittest.mock.patch.object(CHECK.time, 'sleep', clock.sleep):
            self.assertIsNone(CHECK.linger(9, 3.0))
        self.assertEqual(clock(), 3.0)

    def test_a_probe_on_the_mac_is_its_executable_and_on_the_simulator_a_launch_with_the_console(self):
        self.assertEqual(CHECK.probe_command('mac', '/p', 'keep', '/r', 'none'), ['/p', 'keep', '/r', 'none'])
        self.assertEqual(CHECK.probe_command('ios', 'UDID', 'keep', '/r'), ['xcrun', 'simctl', 'launch', '--console', 'UDID', CHECK.BUNDLE, 'keep', '/r'])


class FakeProbe:
    """The probe's process: the lines it says, and whether it still runs when the script looks."""

    def __init__(self, lines: list[str], status: int = 0, running_after_lines: int = 99) -> None:
        self.stdout = iter(lines)
        self.status = status
        self.looked = 0
        self.running_looks = running_after_lines

    def poll(self):
        self.looked += 1
        return None if self.looked <= self.running_looks else self.status

    def wait(self) -> int:
        return self.status


class OneRun(unittest.TestCase):
    """`run_one` with a process table that says what the test needs and a probe that is a list of lines."""

    def run_one(self, mode: str, lines: list[str], web: dict, *, status: int = 0, running_looks: int = 99, platform: str = 'mac'):
        clock = Clock()
        probe = FakeProbe(lines, status, running_looks)
        table = {'before': dict(web.get('before', {})), 'now': dict(web.get('now', {})), 'started': False}

        def popen(command, **kwargs):
            table['started'] = True
            return probe

        def busy_now(platform_, *args):
            return dict(table['now'])

        def candidates(platform_, listing):
            return dict(table['now'] if table['started'] else table['before'])

        out = io.StringIO()
        with unittest.mock.patch.object(CHECK.subprocess, 'Popen', popen), unittest.mock.patch.object(CHECK, 'ps_listing', return_value=''), \
                unittest.mock.patch.object(CHECK, 'candidates', candidates), unittest.mock.patch.object(CHECK, 'busy_now', busy_now), \
                unittest.mock.patch.object(CHECK, 'process_exists', web['exists']), unittest.mock.patch.object(CHECK, 'process_state', return_value='Rs 1 00:15 20.0'), \
                unittest.mock.patch.object(CHECK, 'linger', return_value=web.get('linger')), \
                unittest.mock.patch.object(CHECK.time, 'monotonic', clock), unittest.mock.patch.object(CHECK.time, 'sleep', clock.sleep), unittest.mock.patch.object(sys, 'stdout', out):
            found = CHECK.run_one(platform, '/p', mode, '/r', 'shown', 'trial 0')
        return found, out.getvalue()

    def test_a_busy_process_that_was_there_before_the_probe_is_not_the_pages(self):
        found, out = self.run_one('keep', ['MARK loaded', 'MARK alive-5s', 'MARK alive-15s'], {'before': {200: 0.0}, 'now': {200: 90.0}, 'exists': lambda pid: True})
        self.assertEqual(len(found), 1, 'the control finds no new busy process and fails')
        self.assertIn('no one busy web process', found[0])
        self.assertIn('pid None', out)

    def test_the_new_busy_process_beside_an_old_one_is_the_pages(self):
        found, out = self.run_one('keep', ['MARK loaded', 'MARK alive-5s', 'MARK alive-15s'], {'before': {200: 0.0}, 'now': {200: 90.0, 300: 80.0}, 'exists': lambda pid: True})
        self.assertEqual(found, [])
        self.assertIn('pid 300', out)

    def test_a_probe_that_ends_with_a_status_is_named(self):
        found, _ = self.run_one('keep', ['MARK loaded', 'MARK alive-5s', 'MARK alive-15s'], {'now': {300: 80.0}, 'exists': lambda pid: True}, status=3)
        self.assertEqual(found, ['the probe ended with status 3'])

    def test_a_late_read_of_the_release_after_the_probe_has_ended_is_no_pass(self):
        lines = ['MARK loaded', 'MARK alive-5s', 'MARK releasing', 'MARK released', 'MARK after-6s']
        found, out = self.run_one('release', lines, {'now': {300: 80.0}, 'exists': lambda pid: pid != 300 or False}, running_looks=0)
        self.assertEqual(len(found), 1)
        self.assertIn('the release was read when the probe had ended', found[0])
        self.assertNotIn('gone 0.00', out)

    def test_a_process_that_is_not_alive_just_before_the_release_fails_the_release(self):
        lines = ['MARK loaded', 'MARK alive-5s', 'MARK releasing', 'MARK released', 'MARK after-6s']
        found, out = self.run_one('release', lines, {'now': {300: 80.0}, 'exists': lambda pid: False})
        self.assertIn('pid 300', out)
        self.assertEqual(found, ['the process was not alive just before the release'])

    def test_a_process_that_stays_is_lingered_on_and_the_line_says_for_how_long(self):
        lines = ['MARK loaded', 'MARK alive-5s', 'MARK releasing', 'MARK released', 'MARK after-6s']
        found, out = self.run_one('release', lines, {'now': {300: 80.0}, 'exists': lambda pid: True, 'linger': 0.3})
        self.assertIn('was gone 0.3 s after the probe ended', out)
        self.assertTrue(any('still alive' in problem for problem in found))
        found, out = self.run_one('release', lines, {'now': {300: 80.0}, 'exists': lambda pid: True, 'linger': None})
        self.assertIn('is there 60 s after the probe ended', out)

    def test_a_process_that_goes_is_not_lingered_on(self):
        lines = ['MARK loaded', 'MARK alive-5s', 'MARK releasing', 'MARK released', 'MARK after-6s']
        alive = iter([True, True, False])
        found, out = self.run_one('release', lines, {'now': {300: 80.0}, 'exists': lambda pid: next(alive, False)})
        self.assertNotIn('after the probe ended', out)
        self.assertEqual(found, [])

    def test_the_control_is_not_lingered_on_and_its_line_has_no_release_reading(self):
        found, out = self.run_one('keep', ['MARK loaded', 'MARK alive-5s', 'MARK alive-15s'], {'now': {300: 80.0}, 'exists': lambda pid: True})
        self.assertNotIn('after the probe ended', out)
        self.assertTrue(out.startswith('  try 1') or 'trial 0 keep: pid 300 alive-5s=alive alive-15s=alive' in out)
        self.assertNotIn('gone', out)

    def test_the_notes_of_the_probe_are_printed(self):
        _, out = self.run_one('keep', ['MARK loaded', 'NOTE the view is freed 1 s after the release', 'MARK alive-5s', 'MARK alive-15s'], {'now': {300: 80.0}, 'exists': lambda pid: True})
        self.assertIn('  NOTE the view is freed 1 s after the release', out)


if __name__ == '__main__':
    unittest.main()
