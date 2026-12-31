"""A reading of scripts/ci/page_process.py that the host made late (agency#6269): it says nothing of the page's process and the trial is run once more; what was read in time is judged as ever."""

from __future__ import annotations

import importlib.util
import io
import re
import subprocess
import unittest
import unittest.mock
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PROBE = (ROOT / 'apple' / 'AgencyKit' / 'Tests' / 'PageProcess' / 'PageProbeCore.swift').read_text()
PID = 200


def load():
    spec = importlib.util.spec_from_file_location('page_process', ROOT / 'scripts' / 'ci' / 'page_process.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


CHECK = load()

# The second each mark is said at, and the second the probe ends by itself.
KEEP = {'loaded': 0.0, 'alive-5s': 5.0, 'alive-15s': 15.0}
RELEASE = {'loaded': 0.0, 'alive-5s': 5.0, 'releasing': 19.0, 'released': 20.0, 'after-6s': 26.0}
WATCH = {'loaded': 0.0, 'alive-3s': 3.0, 'told': 20.0, 'after-6s': 26.0}
MARKS = {'keep': KEEP, 'release': RELEASE, 'watch': WATCH, 'watch-loading': WATCH}


class Machine:
    """A probe on one clock with the host: the page's process and the probe live until their seconds, a line is read when it was said or at the second of `stalls`, and each try to find the process takes a second."""

    def __init__(self, mode: str, stalls: dict[str, float] | None = None, page_ends: float | None = None, probe_ends: float | None = None, try_takes: float = 1.0) -> None:
        self.mode, self.stalls, self.try_takes, self.now = mode, stalls or {}, try_takes, 0.0
        self.probe_ends = (17.0 if mode == 'keep' else 26.0) if probe_ends is None else probe_ends
        let_go = 17.0 if mode == 'keep' else 20.1
        self.page_ends = min(let_go if page_ends is None else page_ends, self.probe_ends)
        self.marks = {mark: at for mark, at in MARKS[mode].items() if at <= self.probe_ends}

    def sleep(self, seconds: float) -> None:
        self.now += seconds

    def lines(self):
        for mark, at in self.marks.items():
            self.now = max(self.now, at, self.stalls.get(mark, 0.0))
            yield f'MARK {mark} {at:.3f}'

    def find(self) -> dict[int, float]:
        was_there = self.now < self.page_ends
        self.now += self.try_takes
        return {PID: 120.0} if was_there else {}

    def trial(self):
        return CHECK.run_trial(self.mode, self.lines(), set(), self.find, lambda pid: self.now < self.page_ends, lambda: self.now, self.sleep, lambda pid: 'Rs', lambda text: None, lambda: self.now < self.probe_ends)

    def problems(self) -> list[str]:
        return CHECK.problems(self.trial())


class InTime(unittest.TestCase):
    def test_a_trial_read_in_time_holds_in_every_mode(self):
        for mode in MARKS:
            with self.subTest(mode=mode):
                self.assertEqual(Machine(mode).problems(), [])

    def test_a_process_that_ends_while_its_view_is_held_is_wrong_at_once(self):
        for mode, wrong in (('keep', 'the view is kept and the process is not alive at alive-15s'), ('release', 'the process was not alive just before the release')):
            with self.subTest(mode=mode):
                self.assertEqual(Machine(mode, page_ends=10.0).problems(), [wrong])

    def test_a_process_that_goes_during_the_search_is_wrong_at_once_in_the_watch_too(self):
        self.assertEqual(Machine('watch', page_ends=3.5).problems(), ['the process was not alive before the watch told'])

    def test_a_process_that_stays_after_the_page_was_let_go_is_wrong_at_once_however_late_it_was_read(self):
        for stalls in ({}, {'released': 23.0}):
            with self.subTest(stalls=stalls):
                self.assertEqual(Machine('release', stalls, page_ends=99.0).problems(), ['the process is still alive 2 s after the page was let go'])

    def test_a_late_reading_that_finds_the_process_there_says_that_it_was_there(self):
        self.assertEqual(Machine('release', {'alive-5s': 17.0}).problems(), [])
        self.assertEqual(Machine('keep', {'alive-5s': 13.0, 'alive-15s': 16.5}).problems(), [])


class ACrash(unittest.TestCase):
    """A probe that ends before its own time is red at the first run, read in time or late."""

    def test_a_probe_that_crashes_before_it_lets_the_page_go_is_never_a_late_reading(self):
        for stalls, probe_ends, problem in (({}, 5.5, 'the process was not alive just before the release'), ({'alive-5s': 40.0}, 12.0, CHECK.ENDED_DURING_SEARCH)):
            with self.subTest(stalls=stalls):
                self.assertEqual(Machine('release', stalls, probe_ends=probe_ends).problems()[0], problem)

    def test_a_probe_that_crashes_soon_after_it_let_the_page_go_is_never_a_late_reading(self):
        for second, is_late in ((23.0, False), (26.0, False), (26.001, True)):
            with self.subTest(second=second):
                found = Machine('release', {'released': second}, probe_ends=21.0).problems()
                self.assertEqual(len(found), 1)
                self.assertEqual('the release was read when the probe had ended' in found[0], not is_late, found)

    def test_a_crash_after_the_release_is_named_though_the_marks_before_it_were_read_late(self):
        trial = CHECK.Trial('release', PID, {'alive-5s': False, 'releasing': False, 'released': False}, tries=1, late=True, said_at={'alive-5s': 5.0, 'releasing': 19.0, 'released': 20.0},
                            read_at={'alive-5s': 21.5, 'releasing': 21.5, 'released': 21.5}, release_read_by=21.5)
        self.assertIn('the release was read when the probe had ended', CHECK.problems(trial)[0])


class Late(unittest.TestCase):
    def test_a_search_that_ran_into_the_release_and_lost_the_process_says_nothing(self):
        """The process was found busy, and by the end of the slow search the page had been let go."""
        trial = Machine('release', try_takes=16.0).trial()
        self.assertEqual((trial.pid, trial.alive['alive-5s'], trial.alive['releasing'], trial.gone_after), (PID, False, False, 0.0))
        self.assertEqual(CHECK.problems(trial), [CHECK.READ_LATE])

    def test_a_search_that_began_after_the_page_was_let_go_and_outlasted_the_probe_says_nothing(self):
        for mode, mark in (('watch-loading', 'alive-3s'), ('watch', 'alive-3s'), ('release', 'alive-5s')):
            with self.subTest(mode=mode):
                trial = Machine(mode, {mark: 21.0}).trial()
                self.assertFalse(trial.running_after_search)
                self.assertEqual(CHECK.problems(trial), [CHECK.READ_LATE])

    def test_a_late_reading_of_each_mark_says_nothing(self):
        for mode, mark, second in (('keep', 'alive-15s', 17.5), ('release', 'releasing', 20.5), ('release', 'released', 22.5), ('release', 'released', 27.0), ('watch', 'told', 22.5), ('watch-loading', 'told', 30.0)):
            with self.subTest(mode=mode, mark=mark, second=second):
                self.assertEqual(Machine(mode, {mark: second}).problems(), [CHECK.READ_LATE])

    def test_the_control_searched_late_says_nothing(self):
        trial = Machine('keep', {'alive-5s': 16.5}).trial()
        self.assertEqual(trial.pid, PID)
        self.assertEqual(CHECK.problems(trial), [CHECK.READ_LATE])

    def test_a_reading_in_time_that_found_it_gone_counts_though_the_next_was_late(self):
        self.assertEqual(Machine('release', {'releasing': 20.5}, page_ends=5.5).problems(), ['the process was not alive just before the release'])
        self.assertEqual(Machine('release', {'released': 23.0}, page_ends=10.0).problems(), ['the process was not alive just before the release'])
        self.assertEqual(len(Machine('keep', {'alive-15s': 18.0}, page_ends=5.5).problems()), 2)

    def test_a_release_read_within_the_window_counts_and_one_after_it_does_not(self):
        self.assertEqual(Machine('release', {'released': 22.0}).problems(), [])
        self.assertEqual(Machine('release', {'released': 22.001}).problems(), [CHECK.READ_LATE])

    def test_a_reading_at_the_second_the_page_was_let_go_is_in_time(self):
        held = {'alive-5s': True, 'releasing': False, 'released': False}
        said = {'alive-5s': 5.0, 'releasing': 19.0, 'released': 20.0}
        for second, problem in ((20.0, 'the process was not alive just before the release'), (20.001, CHECK.READ_LATE)):
            with self.subTest(second=second):
                trial = CHECK.Trial('release', PID, held, 0.0, tries=1, said_at=said, read_at={'alive-5s': 6.0, 'releasing': second, 'released': 20.1})
                self.assertEqual(CHECK.problems(trial), [problem])

    def test_the_page_is_let_go_at_its_mark_or_at_the_end_of_the_control(self):
        for mode, second in (('keep', 17.0), ('release', 20.0), ('watch', 20.0)):
            with self.subTest(mode=mode):
                self.assertEqual(CHECK.let_go_at(CHECK.Trial(mode, said_at=MARKS[mode])), second)
        self.assertIsNone(CHECK.let_go_at(CHECK.Trial('keep', said_at={'alive-5s': 5.0})), 'a probe that never came so far let nothing go')

    def test_marks_that_name_no_time_are_judged_as_read_in_time(self):
        trial = CHECK.Trial('release', PID, {'alive-5s': False, 'releasing': False}, 0.0, tries=1, read_at={'alive-5s': 50.0, 'releasing': 50.0})
        self.assertEqual(CHECK.problems(trial), ['the process was not alive just before the release'])


class TheMarks(unittest.TestCase):
    def test_a_mark_is_read_with_the_second_it_was_said_at_or_without_one(self):
        self.assertEqual(CHECK.mark_of('MARK told 12.250\n'), ('told', 12.25))
        self.assertEqual(CHECK.mark_of('MARK told'), ('told', None))
        for line in ('MARK', 'MARK told late', 'MARK told 1.0 2.0', 'MARKED told', 'NOTE told', ''):
            with self.subTest(line=line):
                self.assertIsNone(CHECK.mark_of(line))

    def test_the_delays_are_those_of_the_marks_that_were_read(self):
        trial = CHECK.Trial('release', said_at={'loaded': 0.0, 'alive-5s': 5.0, 'releasing': 19.0}, read_at={'alive-5s': 6.25, 'releasing': 19.04})
        self.assertEqual(CHECK.delays(trial), 'alive-5s 1.2 s, releasing 0.0 s')
        self.assertEqual(CHECK.delays(CHECK.Trial('keep')), '')


class TheProbe(unittest.TestCase):
    def test_the_probe_says_the_second_of_each_mark_by_the_clock_the_host_reads(self):
        self.assertIn('CLOCK_UPTIME_RAW', PROBE)
        self.assertIn('print("MARK", text, String(format: "%.3f", seconds))', PROBE)
        self.assertEqual(len(re.findall(r'print\("MARK"', PROBE)), 1)

    def test_the_second_of_a_release_is_taken_before_the_view_is_let_go(self):
        self.assertLess(PROBE.index('let letGoAt = now()'), PROBE.index('view?.removeFromSuperview()'))
        self.assertIn('mark("released", at: letGoAt)', PROBE)

    def test_the_probe_ends_when_the_script_takes_it_to_end(self):
        def constant(name: str) -> float:
            return float(re.search(rf'static let {name} = (\d+)', PROBE).group(1))

        self.assertEqual(constant('secondsAfterLastLook'), CHECK.RUNS_AFTER_LAST_LOOK)
        self.assertEqual(constant('secondsAfterRelease'), CHECK.RUNS_AFTER_RELEASE)
        self.assertRegex(PROBE, r'mark\("alive-15s"\)\n\s+try\? await Task\.sleep\(for: \.seconds\(secondsAfterLastLook\)\)')
        self.assertRegex(PROBE, r'did not tell within[^\n]+\n\s+try\? await Task\.sleep\(for: \.seconds\(secondsAfterRelease\)\)\n\s+mark\("after-6s"\)')


class TheSecondRun(unittest.TestCase):
    def runs(self, *machines: Machine, statuses: tuple[int, ...] = (0, 0)):
        """`counted_run` on the Mac with a machine for each run of the probe: what it found, how many runs it made, and what it said."""
        left, started, out = list(zip(machines, statuses)), [], io.StringIO()

        def popen(command, **kwargs):
            machine, status = left.pop(0)
            started.append(machine)
            return unittest.mock.Mock(stdout=machine.lines(), poll=lambda: None if machine.now < machine.probe_ends else status, wait=lambda: status)

        with unittest.mock.patch.multiple(CHECK, ps_listing=lambda column='%cpu': '', busy_now=lambda platform: started[-1].find(), process_exists=lambda pid: started[-1].now < started[-1].page_ends,
                                          process_state=lambda pid: 'Rs', linger=lambda *args: 0.0, say=lambda text: print(text, file=out), host_evidence=lambda *args: None), \
                unittest.mock.patch.object(CHECK.subprocess, 'Popen', popen), \
                unittest.mock.patch.object(CHECK.time, 'monotonic', lambda: started[-1].now), unittest.mock.patch.object(CHECK.time, 'sleep', lambda seconds: started[-1].sleep(seconds)):
            found = CHECK.counted_run('mac', '/p', machines[0].mode, '/r', 'trial 0')
        return found, len(started), out.getvalue()

    def test_a_late_run_is_made_again_and_the_second_counts(self):
        for name, machine in (('found and lost', Machine('release', try_takes=16.0)), ('searched too late', Machine('watch-loading', {'alive-3s': 21.0}))):
            with self.subTest(name):
                found, runs, out = self.runs(machine, Machine(machine.mode))
                self.assertEqual((found, runs), ([], 2))
                self.assertIn('again: the first run was read late, and says nothing; this run counts', out)

    def test_two_late_runs_are_red_and_say_that_the_runner_was_late(self):
        found, runs, _ = self.runs(Machine('release', try_takes=16.0), Machine('release', {'released': 23.0}))
        self.assertEqual((found, runs), ([CHECK.READ_LATE], 2))
        self.assertIn('the runner was late', found[0])

    def test_a_second_run_that_is_wrong_is_red_for_what_it_found(self):
        found, _, _ = self.runs(Machine('release', try_takes=16.0), Machine('release', page_ends=99.0))
        self.assertEqual(found, ['the process is still alive 2 s after the page was let go'])

    def test_a_crash_and_a_late_run_that_ended_with_a_status_are_red_after_one_run(self):
        found, runs, _ = self.runs(Machine('release', probe_ends=8.0))
        self.assertEqual((found, runs), (['the process was not alive just before the release', 'the process is still alive 2 s after the page was let go'], 1))
        found, runs, _ = self.runs(Machine('release', try_takes=16.0), statuses=(3,))
        self.assertEqual((found, runs), ([CHECK.READ_LATE, 'the probe ended with status 3'], 1))

    def test_the_delay_of_each_reading_is_in_the_output(self):
        _, _, out = self.runs(Machine('release'))
        self.assertIn('  read after the probe said it: alive-5s 1.0 s, releasing 0.0 s, released 0.0 s, after-6s 0.0 s', out)


if __name__ == '__main__':
    unittest.main()
