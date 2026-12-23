"""The reading of the page's web process by the probe's script (scripts/ci/page_process.py, apple-page-tests.yml): which process is the page's, and what a run must show."""

from __future__ import annotations

import importlib.util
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

LISTING = '''  100  0.0 /System/Library/Frameworks/WebKit.framework/Versions/A/XPCServices/com.apple.WebKit.WebContent.xpc/Contents/MacOS/com.apple.WebKit.WebContent
  200 85.5 /System/Library/Frameworks/WebKit.framework/Versions/A/XPCServices/com.apple.WebKit.WebContent.xpc/Contents/MacOS/com.apple.WebKit.WebContent
  300 70.0 /Library/Developer/CoreSimulator/Volumes/iOS_1/iOS 26.3.simruntime/Contents/Resources/RuntimeRoot/System/Library/ExtensionKit/Extensions/WebContentExtension.appex/WebContentExtension
  400  1.0 /usr/bin/something
broken line
'''


class Clock:
    """Time that only moves when the script sleeps."""

    def __init__(self) -> None:
        self.now = 1000.0

    def __call__(self) -> float:
        return self.now

    def sleep(self, seconds: float) -> None:
        self.now += seconds


def run(mode: str, lines: list[str], alive_until: dict[str, float] | None = None, found: dict[int, float] | None = None, before: set[int] | None = None):
    """A trial with a process that is alive until the probe's mark named in `alive_until` (and, for the poll, a number of seconds after the release)."""
    clock = Clock()
    gone_after_release = (alive_until or {}).get('gone_after', 0.0)
    state = {'released_at': None}

    def is_alive(pid: int) -> bool:
        if state['released_at'] is None:
            return not (alive_until or {}).get('gone_early', False)
        return clock() - state['released_at'] < gone_after_release

    def tell(lines_):
        for line in lines_:
            if line in ('MARK released', 'MARK told'):
                state['released_at'] = clock()
            yield line

    return CHECK.run_trial(mode, tell(lines), before if before is not None else {1}, lambda: found if found is not None else {200: 85.0}, is_alive, clock, clock.sleep)


KEEP = ['MARK loaded', 'MARK alive-5s', 'MARK alive-15s']
RELEASE = ['MARK loaded', 'MARK alive-5s', 'MARK releasing', 'MARK released', 'MARK after-6s']
WATCH = ['MARK loaded', 'MARK alive-3s', 'MARK told', 'MARK after-6s']


class Candidates(unittest.TestCase):
    def test_a_mac_takes_the_mac_web_content_processes_and_not_the_simulators(self):
        self.assertEqual(CHECK.candidates('mac', LISTING), {100: 0.0, 200: 85.5})

    def test_the_simulator_takes_the_runtimes_own_web_content_process(self):
        self.assertEqual(CHECK.candidates('ios', LISTING), {300: 70.0})

    def test_a_listing_without_one_has_none(self):
        self.assertEqual(CHECK.candidates('mac', '  1 0.0 /usr/bin/x\n'), {})


class BusyNewPid(unittest.TestCase):
    def test_the_one_new_busy_process_is_the_pages(self):
        self.assertEqual(CHECK.busy_new_pid({100}, {100: 90.0, 200: 85.0, 201: 0.5}), 200)

    def test_a_process_that_was_there_before_is_not_the_pages(self):
        self.assertIsNone(CHECK.busy_new_pid({200}, {200: 85.0}))

    def test_a_new_process_that_is_not_busy_is_not_the_pages(self):
        self.assertIsNone(CHECK.busy_new_pid(set(), {200: CHECK.BUSY_PERCENT}))
        self.assertEqual(CHECK.busy_new_pid(set(), {200: CHECK.BUSY_PERCENT + 0.1}), 200)

    def test_two_busy_new_processes_are_not_read(self):
        self.assertIsNone(CHECK.busy_new_pid(set(), {200: 85.0, 201: 60.0}))

    def test_none_at_all(self):
        self.assertIsNone(CHECK.busy_new_pid(set(), {}))


class WaitUntilGone(unittest.TestCase):
    def test_a_process_that_goes_after_a_while_is_timed(self):
        clock = Clock()
        seconds = CHECK.wait_until_gone(5, lambda pid: clock() < 1000.5, clock, clock.sleep)
        self.assertIsNotNone(seconds)
        self.assertAlmostEqual(seconds, 0.5, delta=CHECK.POLL_SECONDS)

    def test_a_process_that_is_gone_at_once_takes_no_time(self):
        clock = Clock()
        self.assertEqual(CHECK.wait_until_gone(5, lambda pid: False, clock, clock.sleep), 0.0)

    def test_a_process_that_stays_is_none_after_the_limit(self):
        clock = Clock()
        self.assertIsNone(CHECK.wait_until_gone(5, lambda pid: True, clock, clock.sleep))
        self.assertAlmostEqual(clock(), 1000.0 + CHECK.GONE_WITHIN_SECONDS, delta=CHECK.POLL_SECONDS)

    def test_the_limit_is_reached_and_not_passed_by_one_more_poll(self):
        clock = Clock()
        with unittest.mock.patch.object(CHECK, 'POLL_SECONDS', 0.25):
            self.assertIsNone(CHECK.wait_until_gone(5, lambda pid: True, clock, clock.sleep))
        self.assertEqual(clock(), 1000.0 + CHECK.GONE_WITHIN_SECONDS)


class TheControl(unittest.TestCase):
    def test_a_held_view_with_a_live_process_holds(self):
        trial = run('keep', KEEP)
        self.assertEqual(trial.pid, 200)
        self.assertEqual(CHECK.problems(trial), [])

    def test_a_run_that_finds_no_process_fails_and_does_not_pass(self):
        trial = run('keep', KEEP, found={})
        self.assertIsNone(trial.pid)
        self.assertEqual(len(CHECK.problems(trial)), 1)
        self.assertIn('no one busy web process', CHECK.problems(trial)[0])

    def test_a_process_that_is_gone_while_the_view_is_held_fails(self):
        trial = run('keep', KEEP, alive_until={'gone_early': True})
        self.assertEqual([name for name in ('alive-5s', 'alive-15s') if not trial.alive[name]], ['alive-5s', 'alive-15s'])
        self.assertEqual(len(CHECK.problems(trial)), 2)

    def test_a_process_seen_at_5_s_and_not_at_15_s_names_15_s(self):
        trial = CHECK.Trial('keep', 200, {'alive-5s': True, 'alive-15s': False})
        self.assertEqual(CHECK.problems(trial), ['the view is kept and the process is not alive at alive-15s'])


class TheRelease(unittest.TestCase):
    def test_a_process_gone_at_once_after_the_release_holds(self):
        trial = run('release', RELEASE)
        self.assertEqual(trial.gone_after, 0.0)
        self.assertEqual(CHECK.problems(trial), [])

    def test_a_process_gone_after_one_second_holds(self):
        trial = run('release', RELEASE, alive_until={'gone_after': 1.0})
        self.assertIsNotNone(trial.gone_after)
        self.assertEqual(CHECK.problems(trial), [])

    def test_a_process_that_outlives_two_seconds_fails(self):
        trial = run('release', RELEASE, alive_until={'gone_after': 5.0})
        self.assertIsNone(trial.gone_after)
        self.assertEqual(len(CHECK.problems(trial)), 1)
        self.assertIn('still alive', CHECK.problems(trial)[0])

    def test_no_process_found_fails_a_release_too(self):
        self.assertEqual(len(CHECK.problems(run('release', RELEASE, found={}))), 1)

    def test_a_process_not_alive_just_before_the_release_fails_it(self):
        trial = CHECK.Trial('release', 200, {'alive-5s': True, 'releasing': False}, 0.0)
        self.assertEqual(CHECK.problems(trial), ['the process was not alive just before the release'])

    def test_lines_that_are_not_marks_are_ignored(self):
        trial = run('release', ['2026-12-15 log line', 'MARK', 'MARK a b', *RELEASE])
        self.assertEqual(trial.pid, 200)
        self.assertEqual(sorted(trial.alive), ['after-6s', 'alive-5s', 'released', 'releasing'])

    def test_a_probe_that_fails_before_five_seconds_leaves_no_pid(self):
        trial = run('release', ['FAIL the relay did not say ready'])
        self.assertIsNone(trial.pid)
        self.assertEqual(len(CHECK.problems(trial)), 1)


class WhatTheHostKeptOfAnEnd(unittest.TestCase):
    def test_what_the_probe_prints_besides_its_marks_is_kept_to_the_last_twenty_lines_and_blank_lines_are_not(self):
        trial = run('release', ['one', '', '   ', 'MARK alive-5s', 'NOTE a note', *[f'line {n}' for n in range(25)]])
        self.assertEqual(trial.said, [f'line {n}' for n in range(5, 25)])
        self.assertEqual(run('release', ['MARK loaded', '  FAIL why  ']).said, ['FAIL why'])
        self.assertEqual(run('release', RELEASE).said, [])

    def test_the_log_of_the_probe_is_asked_of_the_simulator_and_its_last_forty_lines_are_kept(self):
        asked = []

        def fake(command, **kwargs):
            asked.append((command, kwargs))
            return unittest.mock.Mock(stdout='\n'.join(f'l{n}' for n in range(60)))

        lines = CHECK.log_of_probe('UDID', fake)
        self.assertEqual(lines, [f'l{n}' for n in range(20, 60)])
        command, kwargs = asked[0]
        self.assertEqual(command[:5], ['xcrun', 'simctl', 'spawn', 'UDID', 'log'])
        self.assertIn('process == "pageprobe"', command)
        self.assertEqual(command[command.index('--last') + 1], '2m')
        self.assertEqual(kwargs['timeout'], 60)
        self.assertIs(kwargs['capture_output'], True)
        self.assertIs(kwargs['text'], True)

    def test_a_log_with_no_line_or_that_cannot_be_read_says_so(self):
        self.assertEqual(CHECK.log_of_probe('U', lambda *a, **k: unittest.mock.Mock(stdout='')), ['the simulator log has no line of the probe'])

        def times_out(*args, **kwargs):
            raise CHECK.subprocess.TimeoutExpired('log', 60)

        def missing(*args, **kwargs):
            raise FileNotFoundError('xcrun')

        self.assertEqual(CHECK.log_of_probe('U', times_out), ['the simulator log could not be read: TimeoutExpired'])
        self.assertEqual(CHECK.log_of_probe('U', missing), ['the simulator log could not be read: FileNotFoundError'])

    def test_a_crash_report_of_the_probe_from_the_last_five_minutes_is_named_with_its_first_lines(self):
        import os
        import tempfile
        from pathlib import Path

        with tempfile.TemporaryDirectory() as folder:
            directory = Path(folder)
            now = 10_000.0
            recent = directory / 'pageprobe-2026-12-19.ips'
            recent.write_text('\n'.join(f'r{n}' for n in range(60)))
            old = directory / 'pageprobe-old.ips'
            old.write_text('old')
            other = directory / 'other-app.ips'
            other.write_text('other')
            os.utime(recent, (now - 300.0, now - 300.0))
            os.utime(old, (now - 301.0, now - 301.0))
            os.utime(other, (now, now))
            self.assertEqual(CHECK.crash_reports(directory, now), ['pageprobe-2026-12-19.ips:', *[f'r{n}' for n in range(40)]])
            self.assertEqual(CHECK.crash_reports(directory, now + 1000.0), ['no crash report of the probe was written'])
            self.assertEqual(CHECK.crash_reports(directory / 'none', now), ['no crash report of the probe was written'])

    def test_the_evidence_of_an_end_names_what_the_probe_said_and_on_the_simulator_its_log_and_reports(self):
        said = []
        trial = CHECK.Trial('keep', said=['FAIL the relay did not say ready'])
        with unittest.mock.patch.object(CHECK, 'log_of_probe', return_value=['pageprobe: log line']) as log, \
                unittest.mock.patch.object(CHECK, 'crash_reports', return_value=['report line']) as reports, \
                unittest.mock.patch.object(CHECK.evidence, 'reports_in_window', return_value=[]) as window:
            verdict = CHECK.host_evidence('ios', 'UDID', trial, said.append)
            self.assertEqual(log.call_args.args, ('UDID',))
            from pathlib import Path
            import time
            self.assertEqual(reports.call_args.args[0], Path.home() / 'Library' / 'Logs' / 'DiagnosticReports')
            self.assertLess(abs(reports.call_args.args[1] - time.time()), 60.0)
            ios = '\n'.join(said)
            said.clear()
            self.assertIsNone(CHECK.host_evidence('mac', '/p', CHECK.Trial('keep'), said.append))
            mac = '\n'.join(said)
        self.assertIn('what the probe said before it ended: FAIL the relay did not say ready', ios)
        self.assertEqual(ios.splitlines()[1:], [
            '  what the simulator log says of the probe app:',
            '    pageprobe: log line',
            '  what the host wrote of a crash of the probe app:',
            '    report line',
            f'  {verdict}',
        ])
        self.assertEqual(verdict, CHECK.OUTSIDE_THE_PAGE + 'the simulator log ends with: pageprobe: log line')
        self.assertEqual(window.call_args.args[1:], (window.call_args.args[1], CHECK.REPORT_AGE_SECONDS))
        self.assertEqual(mac, '  what the probe said before it ended: nothing but its marks')


class CpuAmounts(unittest.TestCase):
    def test_a_percent_is_read_as_it_is_and_a_cpu_time_in_seconds(self):
        self.assertEqual(CHECK.cpu_amount('85.5'), 85.5)
        self.assertEqual(CHECK.cpu_amount('0:12.50'), 12.5)
        self.assertEqual(CHECK.cpu_amount('1:02:03.25'), 3723.25)
        self.assertEqual(CHECK.cpu_amount('2-00:00:01.00'), 172801.0)

    def test_the_busy_one_is_read_by_what_it_used_in_the_interval_and_not_by_its_average(self):
        first = {100: 50.0, 200: 10.0, 300: 5.0}
        second = {100: 50.0, 200: 10.9, 400: 2.0}
        self.assertEqual(CHECK.busy_between(first, second, 1.0)[100], 0.0)
        self.assertAlmostEqual(CHECK.busy_between(first, second, 1.0)[200], 90.0)
        self.assertNotIn(300, CHECK.busy_between(first, second, 1.0))
        self.assertNotIn(400, CHECK.busy_between(first, second, 1.0))


class FindingTheProcess(unittest.TestCase):
    def test_a_process_that_shows_up_on_a_later_reading_is_found(self):
        clock = Clock()
        readings = iter([{}, {}, {200: 85.0}])
        self.assertEqual(CHECK.find_busy_pid({1}, lambda: next(readings), clock.sleep), 200)
        self.assertEqual(clock.now, 1002.0)

    def test_a_process_that_never_shows_up_is_not_found_after_the_tries(self):
        clock = Clock()
        calls = []
        self.assertIsNone(CHECK.find_busy_pid({1}, lambda: calls.append(1) or {}, clock.sleep))
        self.assertEqual(len(calls), CHECK.FINDING_TRIES)

    def test_two_busy_new_processes_are_not_read_even_after_the_tries(self):
        clock = Clock()
        self.assertIsNone(CHECK.find_busy_pid({1}, lambda: {200: 80.0, 201: 90.0}, clock.sleep))

    def test_a_process_that_outlives_its_view_has_its_state_noted(self):
        clock = Clock()
        trial = CHECK.run_trial('release', iter(RELEASE), {1}, lambda: {200: 85.0}, lambda pid: True, clock, clock.sleep, lambda pid: 'S 1 00:20 0.0')
        self.assertEqual(trial.state, 'S 1 00:20 0.0')

    def test_a_process_that_goes_has_no_state_noted(self):
        self.assertEqual(run('release', RELEASE).state, '')


class Notes(unittest.TestCase):
    def test_a_note_of_the_probe_is_kept_and_is_no_reading(self):
        trial = run('release', ['MARK loaded', 'NOTE the view is freed 1 s after the release', 'MARK alive-5s', 'MARK releasing', 'MARK released', 'MARK after-6s'])
        self.assertEqual(trial.notes, ['NOTE the view is freed 1 s after the release'])
        self.assertNotIn('NOTE', trial.alive)


class Report(unittest.TestCase):
    def test_a_run_with_report_never_ends_with_a_failure_status_and_one_without_it_does(self):
        with unittest.mock.patch.object(CHECK, 'run_one', return_value=['the process is still alive']):
            with unittest.mock.patch.object(CHECK.sys, 'stderr'):
                self.assertEqual(CHECK.main(['p', 'ios', '1', 'u', '/r']), 1)
                self.assertEqual(CHECK.main(['p', 'ios', '1', 'u', '/r', 'report']), 0)

    def test_only_the_word_report_is_taken_as_a_sixth_argument(self):
        with unittest.mock.patch.object(CHECK.sys, 'stderr'):
            self.assertEqual(CHECK.main(['p', 'ios', '1', 'u', '/r', 'other']), 2)


class WhatWasSeen(unittest.TestCase):
    def test_the_last_reading_is_kept_when_no_busy_process_is_found(self):
        trial = run('keep', KEEP, found={200: 1.0, 201: 2.0})
        self.assertIsNone(trial.pid)
        self.assertEqual(trial.seen, {200: 1.0, 201: 2.0})
        self.assertEqual(trial.tries, CHECK.FINDING_TRIES)
        self.assertEqual(CHECK.problems(trial), ['no one busy web process was found at 5 s: the control sees nothing, so the run says nothing'])

    def test_each_try_and_what_it_saw_is_logged(self):
        clock = Clock()
        lines = []
        CHECK.run_trial('keep', iter(KEEP), set(), lambda: {200: 1.0}, lambda pid: True, clock, clock.sleep, log=lines.append)
        self.assertEqual(len(lines), CHECK.FINDING_TRIES)
        self.assertIn('try 1 ', lines[0])
        self.assertIn('{200: 1.0}', lines[0])


class WebCommands(unittest.TestCase):
    def test_every_process_with_web_content_in_its_command_is_named_by_pid_and_the_end_of_its_command(self):
        found = CHECK.web_commands(LISTING)
        self.assertEqual([entry.split()[0] for entry in found], ['100', '200', '300'])
        self.assertTrue(all(len(entry) <= 70 for entry in found))

    def test_a_listing_without_one_names_none(self):
        self.assertEqual(CHECK.web_commands('  1 0.0 /usr/bin/x\n'), [])


class Readings(unittest.TestCase):
    def test_every_mode_the_script_reads_on_the_mac_is_one_the_probe_takes(self):
        probe = (ROOT / 'apple' / 'AgencyKit' / 'Tests' / 'PageProcess' / 'PageProbeCore.swift').read_text()
        script = (ROOT / 'scripts' / 'ci' / 'page_process.py').read_text()
        for mode in ('release-long', 'release-close', 'release-blank-wait'):
            self.assertIn(f'"{mode}"', probe)
            self.assertIn(f"'{mode}'", script)


class TheWatch(unittest.TestCase):
    def test_a_page_the_watch_lets_go_whose_process_goes_at_once_holds_in_both_kinds_of_hang(self):
        for mode in ('watch', 'watch-loading'):
            with self.subTest(mode=mode):
                trial = run(mode, WATCH)
                self.assertEqual(trial.pid, 200)
                self.assertEqual(trial.gone_after, 0.0)
                self.assertEqual(CHECK.problems(trial), [])

    def test_a_process_that_outlives_the_watch_by_two_seconds_fails(self):
        for mode in ('watch', 'watch-loading'):
            with self.subTest(mode=mode):
                trial = run(mode, WATCH, alive_until={'gone_after': 5.0})
                self.assertIsNone(trial.gone_after)
                self.assertEqual(CHECK.problems(trial), ['the process is still alive 2 s after the page was let go'])

    def test_a_process_not_alive_when_the_page_was_not_yet_let_go_fails(self):
        trial = CHECK.Trial('watch', 200, {'alive-3s': False, 'told': False}, 0.0)
        self.assertEqual(CHECK.problems(trial), ['the process was not alive before the watch told'])
        unread = CHECK.Trial('watch', 200, {}, 0.0)
        self.assertEqual(CHECK.problems(unread), ['the process was not alive before the watch told'])

    def test_a_watch_that_never_tells_leaves_no_ending_to_read_and_fails(self):
        trial = run('watch-loading', ['MARK loaded', 'MARK alive-3s', 'FAIL the hang watch did not tell within 40 s'])
        self.assertIsNone(trial.gone_after)
        self.assertEqual(CHECK.problems(trial), ['the process is still alive 2 s after the page was let go'])

    def test_no_busy_process_at_3_s_fails_the_watch_too(self):
        trial = run('watch', WATCH, found={})
        self.assertEqual(CHECK.problems(trial), ['no one busy web process was found at 5 s: the control sees nothing, so the run says nothing'])

    def test_the_watch_modes_are_not_read_by_the_control_or_release_rules(self):
        self.assertEqual(CHECK.problems(CHECK.Trial('watch', 200, {'alive-3s': True}, 0.1)), [])
        self.assertEqual(CHECK.problems(CHECK.Trial('watch-loading', 200, {'alive-3s': True}, 0.0)), [])

    def test_every_mode_the_script_runs_is_one_the_probe_takes(self):
        probe = (ROOT / 'apple' / 'AgencyKit' / 'Tests' / 'PageProcess' / 'PageProbeCore.swift').read_text()
        for mode in ('keep', 'release', 'watch', 'watch-loading'):
            self.assertIn(f'"{mode}"', probe)


class TheReleaseReadLate(unittest.TestCase):
    """A process can end with the probe, so a release counts as gone only while the probe still runs."""

    def read(self, running: list[bool], gone_after: float = 0.0):
        clock = Clock()
        looks = iter(running)
        states = {'released_at': None}

        def is_alive(pid: int) -> bool:
            return states['released_at'] is None or clock() - states['released_at'] < gone_after

        def tell():
            for line in RELEASE:
                if line == 'MARK released':
                    states['released_at'] = clock()
                yield line

        return CHECK.run_trial('release', tell(), set(), lambda: {200: 90.0}, is_alive, clock, clock.sleep, lambda pid: 'Rs', lambda text: None, lambda: next(looks, False))

    def test_a_release_read_after_the_probe_ended_is_late_and_fails_though_the_process_is_gone(self):
        trial = self.read([False])
        self.assertTrue(trial.late)
        self.assertIsNone(trial.gone_after)
        self.assertEqual(len(CHECK.problems(trial)), 1)
        self.assertIn('says nothing', CHECK.problems(trial)[0])

    def test_a_release_whose_window_runs_past_the_probes_end_is_late_too(self):
        trial = self.read([True, False], gone_after=0.5)
        self.assertTrue(trial.late)
        self.assertIsNone(trial.gone_after)
        self.assertEqual(len(CHECK.problems(trial)), 1)

    def test_a_release_read_while_the_probe_runs_to_the_end_of_the_window_counts(self):
        trial = self.read([True, True], gone_after=0.5)
        self.assertFalse(trial.late)
        self.assertEqual(CHECK.problems(trial), [])
        self.assertIsNotNone(trial.gone_after)

    def test_a_process_that_stays_while_the_probe_runs_is_still_alive_and_not_late(self):
        trial = self.read([True, True, True], gone_after=9.0)
        self.assertFalse(trial.late)
        self.assertEqual(trial.state, 'Rs')
        self.assertIn('still alive', CHECK.problems(trial)[0])

    def test_a_process_that_stays_after_the_probe_ended_is_late_and_has_no_state(self):
        trial = self.read([False], gone_after=9.0)
        self.assertTrue(trial.late)
        self.assertEqual(trial.state, '')


class WhatEachMarkSays(unittest.TestCase):
    def test_a_mark_before_the_process_is_found_is_not_read_and_one_after_is(self):
        trial = run('release', ['MARK loaded', 'MARK alive-5s', 'MARK releasing', 'MARK released', 'MARK after-6s'])
        self.assertNotIn('loaded', trial.alive)
        self.assertEqual(trial.alive, {'alive-5s': True, 'releasing': True, 'released': False, 'after-6s': False})

    def test_no_mark_is_read_when_no_process_was_found(self):
        self.assertEqual(run('release', RELEASE, found={}).alive, {})

    def test_the_search_for_the_process_sleeps_between_tries_and_not_after_the_last(self):
        clock = Clock()
        self.assertIsNone(CHECK.find_busy_pid(set(), lambda: {}, clock.sleep))
        self.assertEqual(clock(), 1000.0 + CHECK.FINDING_TRIES - 1)

    def test_a_process_found_at_the_last_try_is_found(self):
        clock = Clock()
        readings = iter([{}] * (CHECK.FINDING_TRIES - 1) + [{200: 90.0}])
        self.assertEqual(CHECK.find_busy_pid(set(), lambda: next(readings), clock.sleep), 200)

    def test_a_process_found_at_the_first_try_costs_no_sleep(self):
        clock = Clock()
        self.assertEqual(CHECK.find_busy_pid(set(), lambda: {200: 90.0}, clock.sleep), 200)
        self.assertEqual(clock(), 1000.0)

    def test_the_search_is_six_tries_which_with_the_second_each_reading_takes_spans_the_time_between_the_marks(self):
        self.assertEqual(CHECK.FINDING_TRIES, 6)

    def test_a_process_that_was_there_before_is_not_found_at_any_try(self):
        clock = Clock()
        self.assertIsNone(CHECK.find_busy_pid({200}, lambda: {200: 90.0}, clock.sleep))

    def test_a_trial_without_the_marks_it_needs_fails_by_name(self):
        self.assertEqual(CHECK.problems(CHECK.Trial('keep', 200, {})), ['the view is kept and the process is not alive at alive-5s', 'the view is kept and the process is not alive at alive-15s'])
        self.assertEqual(CHECK.problems(CHECK.Trial('release', 200, {}, 0.0)), ['the process was not alive just before the release'])
        self.assertEqual(CHECK.problems(CHECK.Trial('release', 200, {'releasing': True})), ['the process is still alive 2 s after the page was let go'])

    def test_the_control_and_the_release_are_judged_by_their_own_rules(self):
        self.assertEqual(CHECK.problems(CHECK.Trial('keep', 200, {'alive-5s': True, 'alive-15s': True})), [])
        self.assertEqual(CHECK.problems(CHECK.Trial('keep', 200, {'alive-5s': True, 'alive-15s': True}, None)), [])
        self.assertEqual(CHECK.problems(CHECK.Trial('release', 200, {'releasing': True}, 0.5)), [])


class Usage(unittest.TestCase):
    def test_wrong_arguments_are_refused(self):
        for argv in (['x'], ['x', 'mac', '1', 'a'], ['x', 'tv', '1', 'a', 'b'], ['x', 'mac', '0', 'a', 'b'], ['x', 'mac', 'many', 'a', 'b']):
            with self.subTest(argv=argv), unittest.mock.patch('sys.stderr'):
                self.assertEqual(CHECK.main(argv), 2)

    def test_the_probe_is_asked_with_its_mode_and_the_relay_directory(self):
        self.assertEqual(CHECK.probe_command('mac', '/p/pageprobe', 'keep', '/r'), ['/p/pageprobe', 'keep', '/r', 'shown'])
        self.assertEqual(CHECK.probe_command('mac', '/p/pageprobe', 'release', '/r', 'none'), ['/p/pageprobe', 'release', '/r', 'none'])
        self.assertEqual(CHECK.probe_command('ios', 'UDID', 'release', '/r'), ['xcrun', 'simctl', 'launch', '--console', 'UDID', CHECK.BUNDLE, 'release', '/r'])


if __name__ == '__main__':
    unittest.main()
