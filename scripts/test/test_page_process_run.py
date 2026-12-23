"""The parts of scripts/ci/page_process.py that touch the machine: the process table, a live pid, the probe's process, and a whole run (apple-page-tests.yml, agency#4111)."""

from __future__ import annotations

import importlib.util
import io
import re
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
        self.now = 1000.0

    def __call__(self) -> float:
        return self.now

    def sleep(self, seconds: float) -> None:
        self.now += seconds


APP_LISTING = '  1 0:01.00 /sbin/launchd\n  4242 0:09.00 /Users/x/Containers/Bundle/Application/ID/PageProbe.app/pageprobe\n'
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
        self.assertEqual(run.call_args.kwargs, {'capture_output': True, 'text': True, 'check': True})

    def test_the_state_of_a_process_is_what_ps_says_and_not_listed_when_it_says_nothing(self):
        with unittest.mock.patch.object(CHECK.subprocess, 'run', return_value=subprocess.CompletedProcess([], 0, stdout='  Rs 1 00:15 21.4\n')) as run:
            self.assertEqual(CHECK.process_state(42), 'Rs 1 00:15 21.4')
        self.assertEqual(run.call_args.args[0], ['ps', '-o', 'stat=,ppid=,etime=,%cpu=', '-p', '42'])
        self.assertEqual(run.call_args.kwargs, {'capture_output': True, 'text': True})
        with unittest.mock.patch.object(CHECK.subprocess, 'run', return_value=subprocess.CompletedProcess([], 1, stdout='')):
            self.assertEqual(CHECK.process_state(42), 'not listed')

    def test_busy_now_is_what_each_process_used_between_two_listings(self):
        listings = iter([f'  7 0:10.00 {WEB}\n  8 0:01.00 {WEB}\n', f'  7 0:10.50 {WEB}\n  8 0:01.00 {WEB}\n'])
        clock = Clock()
        with unittest.mock.patch.object(CHECK, 'ps_listing', side_effect=lambda column='%cpu': next(listings)) as listing:
            found = CHECK.busy_now('mac', clock.sleep, 2.0)
        self.assertEqual(clock(), 1002.0)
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
        self.assertEqual(clock(), 1003.0)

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

    verdict = None

    def run_one(self, mode: str, lines: list[str], web: dict, *, status: int = 0, running_looks: int = 99, platform: str = 'mac', listing: str = '', counted: bool = False):
        clock = Clock()
        table = {'before': dict(web.get('before', {})), 'now': dict(web.get('now', {})), 'started': False, 'popens': 0}

        def popen(command, **kwargs):
            table['started'] = True
            table['popens'] += 1
            table['popen'] = (command, kwargs)
            return FakeProbe(lines, status, running_looks)

        def busy_now(platform_, *args):
            return dict(table['now'])

        def candidates(platform_, listing):
            return dict(table['now'] if table['started'] else table['before'])

        self.evidence = []
        out = io.StringIO()
        with unittest.mock.patch.object(CHECK, 'host_evidence', lambda *args: (self.evidence.append(args), self.verdict)[1]), unittest.mock.patch.object(CHECK.subprocess, 'Popen', popen), unittest.mock.patch.object(CHECK, 'ps_listing', return_value=listing), \
                unittest.mock.patch.object(CHECK, 'candidates', candidates), unittest.mock.patch.object(CHECK, 'busy_now', busy_now), \
                unittest.mock.patch.object(CHECK, 'process_exists', web['exists']), unittest.mock.patch.object(CHECK, 'process_state', return_value='Rs 1 00:15 20.0'), \
                unittest.mock.patch.object(CHECK, 'linger', return_value=web.get('linger')), \
                unittest.mock.patch.object(CHECK.time, 'monotonic', clock), unittest.mock.patch.object(CHECK.time, 'sleep', clock.sleep), unittest.mock.patch.object(sys, 'stdout', out):
            found = CHECK.counted_run(platform, '/p', mode, '/r', 'trial 0') if counted else CHECK.run_one(platform, '/p', mode, '/r', 'shown', 'trial 0')
        self.popen = table.get('popen')
        self.popens = table['popens']
        return found, out.getvalue()

    NOTHING = {'now': {}, 'exists': lambda pid: True}
    KEEP = ['MARK loaded', 'MARK alive-5s', 'MARK alive-15s']

    def test_a_counted_run_that_finds_nothing_twice_is_red_after_two_whole_runs_of_the_probe(self):
        found, out = self.run_one('keep', self.KEEP, self.NOTHING, counted=True)
        self.assertEqual(found, [CHECK.FOUND_NOTHING])
        self.assertEqual(self.popens, 2)
        self.assertEqual(out.count('pid None'), 2, 'both runs are logged')
        self.assertIn('again: the first run found no process', out)

    def test_a_probe_that_ended_with_a_status_and_found_no_process_is_not_run_again(self):
        found, _ = self.run_one('keep', self.KEEP, self.NOTHING, status=3, counted=True)
        self.assertEqual(self.popens, 1, 'an app that crashed stays red as it is')
        self.assertEqual(found, [CHECK.FOUND_NOTHING, 'the probe ended with status 3'])

    def test_a_probe_that_ended_before_its_find_mark_never_searched_and_is_red_after_one_run_on_both_platforms(self):
        for platform in ('mac', 'ios'):
            for lines in ([], ['MARK loaded']):
                with self.subTest(platform=platform, lines=lines):
                    found, out = self.run_one('keep', lines, self.NOTHING, platform=platform, listing=APP_LISTING, counted=True)
                    self.assertEqual(found, [CHECK.NEVER_SEARCHED])
                    self.assertEqual(self.popens, 1, 'a run that did not search is not run again, whatever status the launcher gave')
                    self.assertNotIn('again', out)

    def test_a_run_is_judged_as_one_that_searched_only_when_a_try_was_made(self):
        self.assertEqual(CHECK.problems(CHECK.Trial('keep', tries=0)), [CHECK.NEVER_SEARCHED])
        self.assertEqual(CHECK.problems(CHECK.Trial('keep', tries=1)), [CHECK.FOUND_NOTHING])
        self.assertNotEqual(CHECK.NEVER_SEARCHED, CHECK.FOUND_NOTHING)

    def test_a_probe_that_ended_while_the_search_ran_took_the_process_with_it_and_is_red_after_one_run(self):
        mac, ios = {}, {'platform': 'ios', 'listing': APP_LISTING}
        for name, extra in (('mac', {'running_looks': 0, **mac}), ('ios', ios)):
            exists = (lambda pid: True) if name == 'mac' else (lambda pid: False)
            with self.subTest(platform=name):
                found, out = self.run_one('keep', self.KEEP[:2], {'now': {}, 'exists': exists}, counted=True, **extra)
                self.assertEqual(found, [CHECK.ENDED_DURING_SEARCH])
                self.assertEqual(self.popens, 1, 'a probe that was gone when the search ended, and had not said all its marks, is not run again')
                self.assertNotIn('again', out)

    IOS_ENDED = {'platform': 'ios', 'listing': APP_LISTING}
    GONE = {'now': {}, 'exists': lambda pid: False}

    def test_a_search_that_began_after_the_probe_said_all_its_marks_and_ended_is_a_late_reading_and_is_run_again(self):
        for mode, lines in (('keep', self.KEEP), ('release', ['MARK loaded', 'MARK alive-5s', 'MARK releasing', 'MARK released', 'MARK after-6s']), ('watch', ['MARK loaded', 'MARK alive-3s', 'MARK told', 'MARK after-6s'])):
            with self.subTest(mode=mode):
                found, out = self.run_one(mode, lines, self.GONE, counted=True, **self.IOS_ENDED)
                self.assertEqual(found, [CHECK.SEARCHED_AFTER_THE_END], 'a second late reading is red')
                self.assertEqual(self.popens, 2)
                self.assertIn('again: the first run was read after the probe had ended', out)
                self.assertEqual(out.count('pid None'), 2, 'both runs are logged')

    def test_a_late_reading_is_not_a_crash_and_a_crash_is_not_a_late_reading(self):
        found, _ = self.run_one('keep', self.KEEP[:2], self.GONE, counted=True, **self.IOS_ENDED)
        self.assertEqual((found, self.popens), ([CHECK.ENDED_DURING_SEARCH], 1), 'a probe that stopped before its last mark crashed or was ended')
        found, _ = self.run_one('keep', self.KEEP, self.GONE, status=3, counted=True, **self.IOS_ENDED)
        self.assertEqual((found, self.popens), ([CHECK.SEARCHED_AFTER_THE_END, 'the probe ended with status 3'], 1), 'a late reading of a probe that ended with a status is not run again')

    OUTSIDE = CHECK.OUTSIDE_THE_PAGE + 'a report of the probe (pageprobe.ips): EXC_CRASH'

    def test_an_end_that_the_evidence_names_is_a_line_of_the_failure_and_the_trial_is_not_run_again(self):
        self.verdict = self.OUTSIDE
        for lines, problem in (([], CHECK.NEVER_SEARCHED), (self.KEEP[:2], CHECK.ENDED_DURING_SEARCH)):
            with self.subTest(problem=problem):
                found, out = self.run_one('keep', lines, self.GONE, counted=True, **self.IOS_ENDED)
                self.assertEqual(found, [problem, self.OUTSIDE])
                self.assertEqual(self.popens, 1)
                self.assertNotIn('again', out)

    def test_the_verdict_is_not_a_line_of_a_late_reading_which_is_run_again_and_which_the_page_may_still_have_ended(self):
        self.verdict = self.OUTSIDE
        found, _ = self.run_one('keep', self.KEEP, self.GONE, counted=True, **self.IOS_ENDED)
        self.assertEqual((found, self.popens), ([CHECK.SEARCHED_AFTER_THE_END], 2))

    def test_a_trial_with_nothing_to_say_of_how_the_probe_ended_has_no_verdict_line(self):
        found, _ = self.run_one('keep', self.KEEP[:2], self.GONE, counted=True, **self.IOS_ENDED)
        self.assertEqual(found, [CHECK.ENDED_DURING_SEARCH])

    def test_a_late_reading_has_its_evidence_kept_as_an_end_has(self):
        self.run_one('keep', self.KEEP, self.GONE, **self.IOS_ENDED)
        self.assertEqual(len(self.evidence), 1)

    def test_the_last_mark_of_a_mode_is_the_one_the_probe_says_before_it_ends_by_itself(self):
        self.assertEqual(CHECK.last_mark('keep'), 'alive-15s')
        for mode in ('release', 'watch', 'watch-loading'):
            self.assertEqual(CHECK.last_mark(mode), 'after-6s')

    def test_the_trial_says_every_mark_it_read_and_a_search_is_judged_by_them(self):
        trial = CHECK.run_trial('release', iter(['MARK loaded', 'MARK alive-5s', 'MARK releasing']), set(), lambda: {}, lambda pid: True, lambda: 0.0, lambda seconds: None, lambda pid: '', lambda text: None, lambda: False)
        self.assertEqual(trial.marks, ['loaded', 'alive-5s', 'releasing'])
        self.assertEqual(CHECK.problems(trial), [CHECK.ENDED_DURING_SEARCH])
        trial = CHECK.run_trial('release', iter(['MARK loaded', 'MARK alive-5s', 'MARK releasing', 'MARK released', 'MARK after-6s']), set(), lambda: {}, lambda pid: True, lambda: 0.0, lambda seconds: None, lambda pid: '', lambda text: None, lambda: False)
        self.assertEqual(CHECK.problems(trial), [CHECK.SEARCHED_AFTER_THE_END])
        self.assertNotEqual(CHECK.SEARCHED_AFTER_THE_END, CHECK.ENDED_DURING_SEARCH)

    def test_a_probe_that_ended_early_has_what_the_host_kept_of_it_read_and_one_that_did_not_has_not(self):
        ios = {'platform': 'ios', 'listing': APP_LISTING}
        ended = {'now': {}, 'exists': lambda pid: False}
        self.run_one('keep', ['FAIL the relay did not say ready', *self.KEEP], ended, **ios)
        self.assertEqual([(call[0], call[1], call[2].said) for call in self.evidence], [('ios', '/p', ['FAIL the relay did not say ready'])])
        self.run_one('keep', [], ended, **ios)
        self.assertEqual(len(self.evidence), 1, 'a probe that never searched is read too')
        self.run_one('keep', self.KEEP, {'now': {}, 'exists': lambda pid: True}, **ios)
        self.assertEqual(self.evidence, [], 'a probe that still ran when the search ended found nothing, and says nothing of its end')
        self.run_one('keep', self.KEEP, {'now': {4242: 90.0}, 'exists': lambda pid: True}, **ios)
        self.assertEqual(self.evidence, [], 'a process that was found has no end to read')

    def test_a_probe_that_still_ran_when_the_search_ended_and_found_nothing_is_run_again_on_both_platforms(self):
        for name, extra in (('mac', {'running_looks': 99}), ('ios', {'platform': 'ios', 'listing': APP_LISTING})):
            with self.subTest(platform=name):
                found, _ = self.run_one('keep', self.KEEP, {'now': {}, 'exists': lambda pid: True}, counted=True, **extra)
                self.assertEqual(found, [CHECK.FOUND_NOTHING])
                self.assertEqual(self.popens, 2)

    def test_whether_the_probe_still_ran_is_asked_when_no_process_was_found_and_only_then(self):
        asked = []
        trial = CHECK.run_trial('keep', iter(['MARK alive-5s']), set(), lambda: {200: 90.0}, lambda pid: True, lambda: 0.0, lambda seconds: None, lambda pid: '', lambda text: None, lambda: asked.append(1) or True)
        self.assertEqual(asked, [])
        self.assertTrue(trial.running_after_search)
        trial = CHECK.run_trial('keep', iter(['MARK alive-5s']), set(), lambda: {}, lambda pid: True, lambda: 0.0, lambda seconds: None, lambda pid: '', lambda text: None, lambda: False)
        self.assertFalse(trial.running_after_search)
        self.assertEqual(CHECK.problems(trial), [CHECK.ENDED_DURING_SEARCH])

    def test_a_run_that_found_the_process_is_never_run_again_whatever_it_read(self):
        found, _ = self.run_one('release', ['MARK loaded', 'MARK alive-5s', 'MARK releasing', 'MARK released'], {'now': {300: 80.0}, 'exists': lambda pid: True}, counted=True)
        self.assertEqual(self.popens, 1)
        self.assertEqual(len(found), 1, 'the process is still alive after the release')

    def test_a_process_that_was_there_before_the_probe_is_nothing_twice_and_so_red(self):
        found, _ = self.run_one('keep', self.KEEP, {'before': {200: 0.0}, 'now': {200: 90.0}, 'exists': lambda pid: True}, counted=True)
        self.assertEqual(self.popens, 2)
        self.assertEqual(found, [CHECK.FOUND_NOTHING], 'a process that stayed from the first run is in `before` of the second and is not the page\'s')

    def test_the_release_marks_never_look_for_the_process_so_a_process_not_found_at_the_first_mark_is_not_found_later(self):
        looked = []
        trial = CHECK.run_trial('release', iter(['MARK loaded', 'MARK alive-5s', 'MARK releasing', 'MARK released']), set(), lambda: looked.append(1) or {}, lambda pid: True, lambda: 0.0, lambda seconds: None)
        self.assertIsNone(trial.pid)
        self.assertEqual(len(looked), CHECK.FINDING_TRIES, 'the search is made at the finding mark only')
        self.assertEqual(CHECK.problems(trial), [CHECK.FOUND_NOTHING])

    def test_a_busy_process_that_was_there_before_the_probe_is_not_the_pages(self):
        found, out = self.run_one('keep', ['MARK loaded', 'MARK alive-5s', 'MARK alive-15s'], {'before': {200: 0.0}, 'now': {200: 90.0}, 'exists': lambda pid: True})
        self.assertEqual(len(found), 1, 'the control finds no new busy process and fails')
        self.assertIn('no one busy web process', found[0])
        self.assertIn('pid None', out)

    def test_the_new_busy_process_beside_an_old_one_is_the_pages(self):
        found, out = self.run_one('keep', ['MARK loaded', 'MARK alive-5s', 'MARK alive-15s'], {'before': {200: 0.0}, 'now': {200: 90.0, 300: 80.0}, 'exists': lambda pid: True})
        self.assertEqual(found, [])
        self.assertIn('pid 300', out)

    def test_the_probe_is_started_with_its_lines_read_through_a_pipe_and_its_errors_in_them(self):
        self.run_one('keep', ['MARK loaded', 'MARK alive-5s', 'MARK alive-15s'], {'now': {300: 80.0}, 'exists': lambda pid: True})
        command, kwargs = self.popen
        self.assertEqual(command, ['/p', 'keep', '/r', 'shown'])
        self.assertEqual(kwargs, {'stdout': subprocess.PIPE, 'stderr': subprocess.STDOUT, 'text': True})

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

    def test_on_the_simulator_the_app_runs_as_long_as_its_pid_does_and_not_as_long_as_the_launcher(self):
        """`simctl launch --console` ends a little after the app: a late read in that gap is no read of the release."""
        lines = ['MARK loaded', 'MARK alive-5s', 'MARK releasing', 'MARK released', 'MARK after-6s']
        for app_runs, late in ((False, True), (True, False)):
            with self.subTest(app_runs=app_runs):
                page = iter([True, True, True])

                def exists(pid: int, app_runs=app_runs, page=page) -> bool:
                    return app_runs if pid == 4242 else next(page, False)

                found, out = self.run_one('release', lines, {'now': {300: 80.0}, 'exists': exists}, platform='ios', listing=APP_LISTING)
                if late:
                    self.assertEqual(len(found), 1)
                    self.assertIn('the release was read when the probe had ended', found[0])
                else:
                    self.assertEqual(found, [])
                    self.assertIn('gone 0.00 s', out)

    def test_on_the_simulator_without_the_app_in_the_process_table_a_release_is_never_counted_as_gone(self):
        lines = ['MARK loaded', 'MARK alive-5s', 'MARK releasing', 'MARK released', 'MARK after-6s']
        found, _ = self.run_one('release', lines, {'now': {300: 80.0}, 'exists': lambda pid: False}, platform='ios', listing='  1 0:01.00 /sbin/launchd\n')
        self.assertEqual(len(found), 1)
        self.assertIn('the release was read when the probe had ended', found[0])

    def test_on_the_mac_the_probe_runs_as_long_as_its_process_does(self):
        lines = ['MARK loaded', 'MARK alive-5s', 'MARK releasing', 'MARK released', 'MARK after-6s']
        page = iter([True, True, True])
        found, _ = self.run_one('release', lines, {'now': {300: 80.0}, 'exists': lambda pid: next(page, False)}, running_looks=99, listing=APP_LISTING)
        self.assertEqual(found, [])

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


class TheAppPid(unittest.TestCase):
    def test_the_apps_pid_is_the_first_process_that_runs_from_the_probe_app(self):
        self.assertEqual(CHECK.pid_of_app(APP_LISTING), 4242)
        self.assertIsNone(CHECK.pid_of_app('  1 0:01.00 /sbin/launchd\n  x 0:01.00 /a/PageProbe.app/pageprobe\n  7 /b/Other.app/other\n'))
        self.assertIsNone(CHECK.pid_of_app(''))

    def test_the_pid_is_looked_up_at_the_first_mark_and_kept_and_every_line_passes_through(self):
        listings = iter([APP_LISTING, '  9 0:01.00 /x/PageProbe.app/pageprobe\n'])
        app = CHECK.AppPid(lambda: next(listings))
        lines = ['FAIL early', 'MARK loaded', 'MARK alive-5s']
        self.assertEqual(list(app.watching(iter(lines))), lines)
        self.assertEqual(app.pid, 4242)

    def test_a_line_that_is_not_a_mark_looks_nothing_up(self):
        app = CHECK.AppPid(lambda: self.fail('the process table was read'))
        self.assertEqual(list(app.watching(iter(['MARKED', 'test.pageprobe: 5']))), ['MARKED', 'test.pageprobe: 5'])
        self.assertFalse(app.is_running())

    def test_the_app_is_running_while_its_pid_exists_and_not_before_it_is_found(self):
        app = CHECK.AppPid(lambda: APP_LISTING)
        self.assertFalse(app.is_running())
        list(app.watching(iter(['MARK loaded'])))
        with unittest.mock.patch.object(CHECK, 'process_exists', return_value=True) as exists:
            self.assertTrue(app.is_running())
        exists.assert_called_once_with(4242)
        with unittest.mock.patch.object(CHECK, 'process_exists', return_value=False):
            self.assertFalse(app.is_running())


class TheTimeline(unittest.TestCase):
    """The probe's timeline and the script's search and window are bound to each other."""

    def constant(self, name: str) -> int:
        text = (ROOT / 'apple' / 'AgencyKit' / 'Tests' / 'PageProcess' / 'PageProbeCore.swift').read_text()
        found = re.search(rf'static let {name} = (\d+)', text)
        self.assertIsNotNone(found, name)
        return int(found.group(1))

    def test_the_release_comes_after_the_script_has_searched_for_the_process(self):
        self.assertEqual(CHECK.SEARCH_SECONDS, 2 * CHECK.FINDING_TRIES - 1)
        self.assertGreater(self.constant('secondsBeforeRelease'), CHECK.SEARCH_SECONDS)

    def test_the_watch_modes_tell_after_the_script_has_searched_for_the_process(self):
        self.assertGreater(self.constant('secondsToTell'), self.constant('secondsBeforeLookInWatch') + CHECK.SEARCH_SECONDS)

    def test_the_finding_marks_come_before_the_marks_of_the_release_in_the_probe(self):
        text = (ROOT / 'apple' / 'AgencyKit' / 'Tests' / 'PageProcess' / 'PageProbeCore.swift').read_text()
        self.assertLess(text.index('mark("alive-5s")'), text.index('mark("releasing")'))
        self.assertLess(text.index('mark("alive-3s")'), text.index('mark("after-6s")'))
        self.assertFalse(set(CHECK.FINDING_MARKS) & set(CHECK.ENDING_MARKS))

    def test_the_probe_keeps_running_after_the_release_longer_than_the_window(self):
        self.assertGreater(self.constant('secondsAfterRelease'), CHECK.GONE_WITHIN_SECONDS)


class TheCommandLine(unittest.TestCase):
    def main(self, argv: list[str], failing: list[str] | None = None):
        calls = []

        def run_one(platform, target, mode, relay, placement, label):
            calls.append((platform, target, mode, relay, placement, label))
            return list(failing or [])

        err = io.StringIO()
        with unittest.mock.patch.object(CHECK, 'run_one', run_one), unittest.mock.patch.object(sys, 'stderr', err):
            status = CHECK.main(argv)
        return status, calls, err.getvalue()

    def test_the_mac_runs_each_trial_as_the_control_and_the_release_and_then_reads_five_more(self):
        status, calls, _ = self.main(['p', 'mac', '2', '/probe', '/relay'])
        self.assertEqual(status, 0)
        self.assertEqual([call[2:] for call in calls[:8]], [(mode, '/relay', 'shown', f'trial {number}') for number in range(2) for mode in ('keep', 'release', 'watch', 'watch-loading')])
        self.assertEqual(calls[8:], [('mac', '/probe', 'release', '/relay', 'offscreen', 'reading, view offscreen'), ('mac', '/probe', 'release', '/relay', 'none', 'reading, view none'),
                                     ('mac', '/probe', 'release-long', '/relay', 'shown', 'reading, release-long'), ('mac', '/probe', 'release-close', '/relay', 'shown', 'reading, release-close'),
                                     ('mac', '/probe', 'release-blank-wait', '/relay', 'shown', 'reading, release-blank-wait')])

    def test_the_simulator_runs_one_warm_up_that_is_not_counted_and_then_the_trials(self):
        status, calls, _ = self.main(['p', 'ios', '3', 'UDID', '/relay'])
        self.assertEqual(status, 0)
        self.assertEqual(calls[0][2:], ('keep', '/relay', 'shown', 'warm-up (not counted)'))
        self.assertEqual([call[2] for call in calls[1:]], ['keep', 'release', 'watch', 'watch-loading'] * 3)
        self.assertEqual([call[5] for call in calls[1:5]], ['trial 0'] * 4)
        self.assertEqual({call[1] for call in calls}, {'UDID'})

    def test_the_mac_has_no_warm_up(self):
        _, calls, _ = self.main(['p', 'mac', '1', '/probe', '/relay'])
        self.assertNotIn('warm-up (not counted)', [call[5] for call in calls])

    def test_a_warm_up_that_has_a_problem_is_said_and_does_not_fail_the_run(self):
        calls = iter([['no one busy web process was found']] + [[]] * 4)
        out = io.StringIO()
        with unittest.mock.patch.object(CHECK, 'run_one', side_effect=lambda *args: next(calls)), unittest.mock.patch.object(sys, 'stderr', io.StringIO()), unittest.mock.patch.object(CHECK, 'say', out.write):
            status = CHECK.main(['p', 'ios', '1', 'UDID', '/relay'])
        self.assertEqual(status, 0)
        self.assertIn('WARM-UP, not counted: no one busy web process was found', out.getvalue())

    def main_with(self, results: list[list[str]], argv: list[str] | None = None):
        """`main` on the simulator with each `run_one` answering the next list; what it was asked and what was said."""
        asked, said = [], []
        answers = iter(results)

        def run_one(platform, target, mode, relay, placement, label):
            asked.append((mode, label))
            return list(next(answers, []))

        with unittest.mock.patch.object(CHECK, 'run_one', run_one), unittest.mock.patch.object(sys, 'stderr', io.StringIO()), unittest.mock.patch.object(CHECK, 'say', said.append):
            status = CHECK.main(argv or ['p', 'ios', '1', 'UDID', '/relay'])
        return status, asked, said

    def test_a_trial_that_found_no_process_is_run_once_more_and_the_second_run_counts(self):
        status, asked, said = self.main_with([[], [], [CHECK.FOUND_NOTHING], [], [], []])
        self.assertEqual(status, 0)
        self.assertEqual(asked, [('keep', 'warm-up (not counted)'), ('keep', 'trial 0'), ('release', 'trial 0'), ('release', 'trial 0, again'), ('watch', 'trial 0'), ('watch-loading', 'trial 0')])
        self.assertTrue(any('again: the first run found no process' in line for line in said), said)

    def test_a_second_run_that_finds_nothing_fails_and_is_not_run_a_third_time(self):
        status, asked, _ = self.main_with([[], [], [CHECK.FOUND_NOTHING], [CHECK.FOUND_NOTHING], [], []])
        self.assertEqual(status, 1)
        self.assertEqual([label for _, label in asked].count('trial 0, again'), 1)
        self.assertEqual(len(asked), 6)

    def test_a_trial_that_found_the_process_and_read_it_wrong_is_never_run_again(self):
        status, asked, said = self.main_with([[], ['the process is still alive'], [], [], []])
        self.assertEqual(status, 1)
        self.assertEqual(len(asked), 5)
        self.assertFalse(any('again' in label for _, label in asked))
        self.assertFalse(any('again: the first run' in line for line in said))

    def test_a_run_that_found_nothing_and_has_another_problem_beside_it_is_not_run_again(self):
        status, asked, _ = self.main_with([[], [CHECK.FOUND_NOTHING, 'another'], [], [], []])
        self.assertEqual(status, 1)
        self.assertNotIn(('keep', 'trial 0, again'), asked)
        self.assertEqual(len(asked), 5)

    def test_the_mac_runs_a_counted_trial_again_in_the_same_way(self):
        status, asked, _ = self.main_with([[CHECK.FOUND_NOTHING]], ['p', 'mac', '1', '/probe', '/relay'])
        self.assertEqual(asked[:2], [('keep', 'trial 0'), ('keep', 'trial 0, again')])

    def test_the_counted_trials_fail_as_before_when_the_warm_up_was_fine(self):
        calls = iter([[]] + [['the process is still alive']] * 4)
        with unittest.mock.patch.object(CHECK, 'run_one', side_effect=lambda *args: next(calls)), unittest.mock.patch.object(sys, 'stderr', io.StringIO()):
            self.assertEqual(CHECK.main(['p', 'ios', '1', 'UDID', '/relay']), 1)

    def test_a_problem_fails_the_run_and_is_printed_as_a_failure(self):
        status, _, err = self.main(['p', 'ios', '1', 'UDID', '/relay'], ['the process is still alive'])
        self.assertEqual(status, 1)
        self.assertEqual(err.count('  FAIL: the process is still alive'), 4)

    def test_with_report_a_problem_is_printed_as_a_report_and_the_status_is_zero(self):
        status, _, err = self.main(['p', 'ios', '1', 'UDID', '/relay', 'report'], ['the process is still alive'])
        self.assertEqual(status, 0)
        self.assertEqual(err.count('  REPORT: the process is still alive'), 4)
        self.assertNotIn('FAIL', err)

    def test_a_reading_on_the_mac_that_has_a_problem_does_not_fail_the_run(self):
        calls = iter([[], [], [], []] + [['a reading problem']] * 10)
        with unittest.mock.patch.object(CHECK, 'run_one', side_effect=lambda *args: next(calls)), unittest.mock.patch.object(sys, 'stderr', io.StringIO()):
            self.assertEqual(CHECK.main(['p', 'mac', '1', '/p', '/r']), 0)

    def test_wrong_arguments_print_the_usage_and_fail(self):
        for argv in (['p'], ['p', 'mac', '0', '/p', '/r'], ['p', 'x', '1', '/p', '/r'], ['p', 'mac', 'n', '/p', '/r'], ['p', 'mac', '1', '/p', '/r', 'other'], ['p', 'mac', '1', '/p']):
            with self.subTest(argv=argv):
                status, calls, err = self.main(argv)
                self.assertEqual(status, 2)
                self.assertEqual(calls, [])
                self.assertIn('page_process.py <mac|ios> <trials>', err)

    def test_run_as_a_program_without_arguments_ends_with_the_usage_status(self):
        done = subprocess.run([sys.executable, '-I', '-B', str(ROOT / 'scripts' / 'ci' / 'page_process.py')], capture_output=True, text=True)
        self.assertEqual(done.returncode, 2)
        self.assertIn('Usage', done.stderr + 'Usage') if False else self.assertIn('page_process.py <mac|ios>', done.stderr)


class WebCommandsText(unittest.TestCase):
    def test_a_command_is_cut_to_its_last_sixty_characters_after_the_pid(self):
        command = '/a/' + 'b' * 100 + '/WebContent'
        self.assertEqual(CHECK.web_commands(f'  7 0:01.00 {command}\n'), [f'7 ...{command[-60:]}'])
        self.assertEqual(len(CHECK.web_commands(f'  7 0:01.00 {command}\n')[0]), len('7 ...') + 60)


if __name__ == '__main__':
    unittest.main()
