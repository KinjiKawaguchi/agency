"""The time of each file of the Apple mutants (scripts/ci/apple_mutants.py): the share of the limit a file is given, what Muter printed when it was killed, the processes that are killed with it,
and the record that names the part of the run a file was in when its time ended. They are apart from test_apple_mutants.py so that neither file takes more than the time a mutant may cost."""
from __future__ import annotations

import contextlib
import io
import json
import os
import stat
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts' / 'ci'))
sys.path.insert(0, str(Path(__file__).resolve().parent))

import apple_mutants as AM  # noqa: E402
from test_apple_mutants import FAKE, ONE, REPORT  # noqa: E402


DISCOVERED = '\x1b[32m✅ In total, Muter discovered 4 mutants in 1 files\x1b[0m\n'
BASELINE = '📊 Determined baseline for mutation testing.\n'


class HowFarMuterGot(unittest.TestCase):
    def test_a_run_that_printed_nothing_had_not_found_its_mutants(self) -> None:
        self.assertEqual(AM.seen_in(''), {'phase': 'before mutants', 'found': None, 'started': None})

    def test_a_run_that_found_its_mutants_and_not_its_baseline_is_in_the_baseline(self) -> None:
        self.assertEqual(AM.seen_in(DISCOVERED + 'Running your test suite to determine a baseline\n'), {'phase': 'baseline', 'found': 4, 'started': None})

    def test_a_run_with_its_baseline_is_in_its_mutants_at_the_last_one_it_began_and_the_terminal_codes_do_not_hide_the_words(self) -> None:
        text = DISCOVERED + BASELINE + '\x1b[1A\x1b[KInserting mutant 2 of 4 \nPercentage complete:  25%\r\x1b[1A\x1b[KInserting mutant 3 of 4 \n'
        self.assertEqual(AM.seen_in(text), {'phase': 'mutants', 'found': 4, 'started': 3})

    def test_the_last_count_of_mutants_found_is_the_one_kept(self) -> None:
        self.assertEqual(AM.seen_in('Muter discovered 2 mutants in 1 files\nMuter discovered 9 mutants in 1 files\n')['found'], 9)


class TheShareOfAFile(unittest.TestCase):
    def test_the_last_file_has_all_that_is_left(self) -> None:
        self.assertEqual((AM.share_of(1500, 1), AM.share_of(80, 1)), (1500, 80))

    def test_a_file_has_its_part_of_the_time_that_is_left(self) -> None:
        self.assertEqual((AM.share_of(1500, 2), AM.share_of(1500, 3)), (750, 500))

    def test_a_file_has_the_floor_when_its_part_is_less(self) -> None:
        self.assertEqual((AM.share_of(1500, 5), AM.share_of(1500, 12), AM.SHARE_FLOOR_SECONDS), (450, 450, 450))

    def test_a_file_has_never_more_than_is_left_whatever_the_floor(self) -> None:
        self.assertEqual(AM.share_of(300, 5), 300)


class OnATerminal(unittest.TestCase):
    def test_what_a_process_prints_is_in_the_log_and_in_the_output(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            log = Path(directory) / 'log'
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                code = AM.run_muter(['sh', '-c', 'echo first; echo second'], directory, 30, log)
            self.assertEqual(code, (0, False))
            self.assertEqual(log.read_text().split(), ['first', 'second'])
            self.assertEqual(out.getvalue().split(), ['first', 'second'])

    def test_what_a_process_printed_is_there_when_it_is_killed_at_the_limit(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            log = Path(directory) / 'log'
            with contextlib.redirect_stdout(io.StringIO()):
                code = AM.run_muter([sys.executable, '-c', 'import time; print("found 4 mutants"); time.sleep(30)'], directory, 1, log)
            self.assertEqual(code, (None, True))
            self.assertIn('found 4 mutants', log.read_text())

    def test_the_error_output_is_in_the_log_too(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            log = Path(directory) / 'log'
            with contextlib.redirect_stdout(io.StringIO()):
                AM.run_muter(['sh', '-c', 'echo said-on-error >&2'], directory, 30, log)
            self.assertIn('said-on-error', log.read_text())

    def test_a_run_leaves_no_open_file_behind_it_whether_it_ended_or_was_killed(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            log = Path(directory) / 'log'
            before = len(os.listdir('/dev/fd'))
            with contextlib.redirect_stdout(io.StringIO()):
                AM.run_muter(['sh', '-c', 'echo done'], directory, 30, log)
                AM.run_muter(['sleep', '30'], directory, 1, log)
            self.assertEqual(len(os.listdir('/dev/fd')), before)

    def test_a_process_left_behind_that_holds_the_terminal_does_not_hold_the_run(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            log = Path(directory) / 'log'
            begun = time.monotonic()
            with contextlib.redirect_stdout(io.StringIO()):
                code = AM.run_muter(['sh', '-c', 'echo before; sleep 20 & echo after'], directory, 30, log)
            self.assertEqual(code, (0, False))
            self.assertLess(time.monotonic() - begun, 10)
            self.assertEqual(log.read_text().split(), ['before', 'after'])

    def test_a_process_that_left_the_group_of_its_parent_is_killed_with_it(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            ready, marker = Path(directory) / 'ready', Path(directory) / 'lived-on'
            child = Path(directory) / 'child.py'
            child.write_text(f'import os, time\nos.setsid()\nopen({str(ready)!r}, "w").close()\ntime.sleep(1)\nopen({str(marker)!r}, "w").close()\n')
            self.assertEqual(AM.run_muter(['sh', '-c', f'{sys.executable} {child} & wait'], directory, 0.8), (None, True))
            self.assertTrue(ready.exists(), 'the process had not started when the limit came: the check below would prove nothing')
            time.sleep(1.2)
            self.assertFalse(marker.exists(), 'a process of another session survived the limit')

    def test_a_process_left_behind_by_one_that_ended_is_killed_with_the_group(self) -> None:
        for log in (None, 'log'):
            with self.subTest(log=log), tempfile.TemporaryDirectory() as directory:
                ready, marker = Path(directory) / 'ready', Path(directory) / 'lived-on'
                script = f'( (touch {ready}; sleep 0.8; touch {marker}) & ) ; sleep 30'
                with contextlib.redirect_stdout(io.StringIO()):
                    self.assertEqual(AM.run_muter(['sh', '-c', script], directory, 0.3, Path(directory) / log if log else None), (None, True))
                self.assertTrue(ready.exists(), 'the process had not started when the limit came: the check below would prove nothing')
                time.sleep(0.9)
                self.assertFalse(marker.exists(), 'a process left behind by the one that ended survived the limit')

    def test_the_whole_of_a_long_output_is_in_the_log(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            log = Path(directory) / 'log'
            with contextlib.redirect_stdout(io.StringIO()):
                AM.run_muter([sys.executable, '-c', 'for number in range(20000): print(number)'], directory, 60, log)
            self.assertEqual(log.read_text().split()[-1], '19999')
            self.assertEqual(len(log.read_text().split()), 20000)

    def test_what_is_read_from_the_terminal_is_in_the_file_while_the_terminal_is_open(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            log = Path(directory) / 'log'
            master, slave = os.pipe()
            finished = threading.Event()
            with open(log, 'wb') as printed:
                reader = threading.Thread(target=AM.copy_terminal, args=(master, printed, finished), daemon=True)
                reader.start()
                try:
                    os.write(slave, b'found 4 mutants\n')
                    deadline = time.monotonic() + 10
                    while time.monotonic() < deadline and log.read_bytes() != b'found 4 mutants\n':
                        time.sleep(0.05)
                    self.assertEqual(log.read_bytes(), b'found 4 mutants\n', 'the text waited in the buffer of the file while the process still held the terminal')
                finally:
                    os.close(slave)
                    finished.set()
                    reader.join()
                    os.close(master)

    def test_the_run_waits_for_the_copy_of_the_terminal_to_end_before_it_reads_the_log(self) -> None:
        copy = AM.copy_terminal

        def late(master: int, into, finished: threading.Event) -> None:
            time.sleep(0.6)
            copy(master, into, finished)

        with tempfile.TemporaryDirectory() as directory:
            out = io.StringIO()
            with mock.patch.object(AM, 'copy_terminal', late), contextlib.redirect_stdout(out):
                AM.run_muter(['sh', '-c', 'echo printed'], directory, 30, Path(directory) / 'log')
            self.assertEqual(out.getvalue().split(), ['printed'])

    def test_a_run_on_a_terminal_leaves_no_descriptor_open(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            before = len(os.listdir('/dev/fd'))
            with contextlib.redirect_stdout(io.StringIO()):
                AM.run_muter(['sh', '-c', 'echo done'], directory, 30, Path(directory) / 'log')
            self.assertEqual(len(os.listdir('/dev/fd')), before)

    def test_the_processes_below_a_process_include_the_ones_below_those(self) -> None:
        process = subprocess.Popen(['sh', '-c', 'sh -c "sleep 5 & wait" & wait'])
        try:
            time.sleep(0.7)
            self.assertEqual(len(AM.descendants(process.pid)), 2)
        finally:
            AM.kill_tree(process)
            process.wait()

    def test_the_processes_below_one_are_found_by_their_parents(self) -> None:
        process = subprocess.Popen(['sh', '-c', 'sleep 5 & sleep 5 & wait'])
        try:
            subprocess.run(['sleep', '0.5'], check=True)
            self.assertEqual(len(AM.descendants(process.pid)), 2)
            self.assertEqual(AM.descendants(process.pid + 10_000_000), [])
        finally:
            AM.kill_tree(process)
            process.wait()


class TheTimeOfEachFile(unittest.TestCase):
    def setUp(self) -> None:
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.repo = Path(self.directory.name)

    def fake_muter(self, report: dict | None, script: str) -> Path:
        bin_dir = self.repo / 'bin'
        bin_dir.mkdir(exist_ok=True)
        muter = bin_dir / 'muter'
        muter.write_text(script)
        muter.chmod(muter.stat().st_mode | stat.S_IEXEC)
        if report is not None:
            (bin_dir / 'report.json').write_text(json.dumps(report))
        (bin_dir / 'exit-code').write_text('0')
        return muter

    def call(self, *args: str) -> tuple[int, str]:
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            code = AM.main(list(args))
        return code, out.getvalue()

    def plan_file(self, files: list[str], suites: list[str]) -> Path:
        path = self.repo / 'plan.json'
        path.write_text(json.dumps(AM.Plan(files, suites, [])._asdict()))
        (self.repo / AM.PACKAGE).mkdir(parents=True, exist_ok=True)
        return path

    def run_files(self, script: str, files: list[str], limit: str, report: dict | None = REPORT, takes: dict[str, float] | None = None) -> tuple[dict, str]:
        """Runs the plan with a clock of the test's own, which moves only by the seconds `takes` gives a file (none for the others): what a file is given and what is said of it do
        not depend on how fast this machine starts a process. That the real limit ends a run is checked above, on `run_muter` itself."""
        muter = self.fake_muter(report, script)
        plan = self.plan_file(files, ['ATests', 'BTests'])
        run_muter, now = AM.run_muter, [0.0]

        def run_by_the_clock(command: list[str], cwd: str, share: float, log: Path) -> tuple[int | None, bool]:
            seconds = next((one for name, one in (takes or {}).items() if name in command), 0.0)
            code, _ = run_muter(command, cwd, 60, log)
            now[0] += min(seconds, share)
            return (None, True) if seconds > share else (code, False)

        clock = SimpleNamespace(monotonic=lambda: now[0])
        with mock.patch.object(AM, 'SHARE_FLOOR_SECONDS', 0), mock.patch.object(AM, 'run_muter', run_by_the_clock), mock.patch.object(AM, 'time', clock):
            code, text = self.call('run', '--repo', str(self.repo), '--plan', str(plan), '--muter', str(muter), '--limit', limit, '--out', str(self.repo / 'result.json'))
        self.assertEqual(code, 1 if json.loads((self.repo / 'result.json').read_text())['error'] and not json.loads((self.repo / 'result.json').read_text())['limitReached'] else 0)
        return json.loads((self.repo / 'result.json').read_text()), text

    def test_a_file_that_does_not_end_in_its_share_is_named_and_the_files_after_it_are_run(self) -> None:
        result, text = self.run_files(FAKE, ['Sources/A.swift', 'Sources/B.swift', 'Sources/C.swift'], '3', takes={'Sources/A.swift': 30})
        self.assertEqual(result['judged'], ['Sources/B.swift', 'Sources/C.swift'])
        self.assertEqual(result['notJudged'], [{'file': 'Sources/A.swift', 'reason': 'its share of the time limit (1 s) was reached'}])
        self.assertEqual((result['limitReached'], result['error']), (True, 'the time limit was reached'))
        self.assertEqual([one['outcome'] for one in result['files']], ['limit', 'judged', 'judged'])
        self.assertIn('- `Sources/A.swift`: its share of the time limit (1 s) was reached', text)

    def test_the_share_is_of_the_time_that_is_left_so_a_file_that_ends_early_leaves_its_time_to_the_next(self) -> None:
        result, _ = self.run_files(FAKE, ['Sources/A.swift', 'Sources/B.swift'], '3', takes={'Sources/B.swift': 1.7})
        self.assertEqual(result['judged'], ['Sources/A.swift', 'Sources/B.swift'], 'B takes 1.7 s: more than the half of the limit, and less than what A left')
        self.assertEqual(result['limitReached'], False)

    def test_the_time_a_file_took_is_gone_for_the_next(self) -> None:
        result, _ = self.run_files(FAKE, ['Sources/A.swift', 'Sources/B.swift'], '8', takes={'Sources/A.swift': 3, 'Sources/B.swift': 6})
        self.assertEqual(result['notJudged'], [{'file': 'Sources/B.swift', 'reason': 'the time limit was reached'}])
        self.assertEqual([one['seconds'] for one in result['files']], [3, 5])

    def test_the_last_file_that_does_not_end_is_named_with_the_limit_and_not_with_a_share(self) -> None:
        result, _ = self.run_files(FAKE, ['Sources/A.swift', 'Sources/B.swift'], '1', takes={'Sources/B.swift': 30})
        self.assertEqual(result['notJudged'], [{'file': 'Sources/B.swift', 'reason': 'the time limit was reached'}])

    def test_each_file_has_a_record_of_its_time_suites_and_how_far_it_got(self) -> None:
        said = "printf 'In total, Muter discovered 3 mutants in 1 files\\nDetermined baseline for mutation testing\\nInserting mutant 2 of 3\\n'\n"
        script = FAKE.replace('while [ $# -gt 0 ]', 'case "$*" in *Sources/A.swift*) ' + said + ';; esac\nwhile [ $# -gt 0 ]', 1)
        result, text = self.run_files(script, ['Sources/A.swift', 'Sources/B.swift'], '8', takes={'Sources/A.swift': 30})
        cut, judged = result['files']
        self.assertEqual((cut['file'], cut['outcome'], cut['phase'], cut['found'], cut['started'], cut['suites']), ('Sources/A.swift', 'limit', 'mutants', 3, 2, 2))
        self.assertEqual((cut['seconds'], judged['seconds']), (4, 0))
        self.assertEqual((judged['file'], judged['outcome'], judged['phase'], judged['found'], judged['suites']), ('Sources/B.swift', 'judged', 'before mutants', 5, 2))
        self.assertIn('Where the time went in the files that did not end in theirs:', text)
        self.assertIn('- `Sources/A.swift`: 3 mutants found, the baseline run ended and 2 of them begun, in 4 s', text)

    def test_the_seconds_of_a_run_are_the_time_it_took_and_each_file_has_its_own(self) -> None:
        result, _ = self.run_files(FAKE, ['Sources/A.swift', 'Sources/B.swift'], '30', takes={'Sources/A.swift': 3.2, 'Sources/B.swift': 5.1})
        self.assertEqual([one['seconds'] for one in result['files']], [3, 5])
        self.assertEqual(result['seconds'], 8)

    def test_the_log_of_an_earlier_run_is_not_read_for_a_file_that_was_not_started(self) -> None:
        out = self.repo / 'out'
        out.mkdir()
        (out / 'muter-log-0.txt').write_text(DISCOVERED + BASELINE)
        muter = self.fake_muter(REPORT, FAKE)
        plan = self.plan_file(['Sources/A.swift'], ['ATests'])
        self.call('run', '--repo', str(self.repo), '--plan', str(plan), '--muter', str(muter), '--limit', '0', '--out', str(out / 'result.json'))
        self.assertEqual(json.loads((out / 'result.json').read_text())['files'][0]['phase'], 'not started')

    def test_a_file_with_no_time_left_is_recorded_as_not_started(self) -> None:
        result, text = self.run_files(FAKE, ['Sources/A.swift'], '0')
        self.assertEqual(result['files'], [{'file': 'Sources/A.swift', 'seconds': 0, 'suites': 2, 'phase': 'not started', 'found': None, 'started': None, 'outcome': 'limit'}])
        self.assertIn('- `Sources/A.swift`: no time was left for it', text)

    def test_a_file_with_nothing_to_change_and_one_that_broke_are_recorded_by_how_they_ended(self) -> None:
        said = AM.NO_MUTANT_SAID
        script = FAKE.replace('exit "$(cat', f'case "$all" in *Sources/A.swift*) echo "{said}"; exit {AM.NO_MUTANT_EXIT};; *Sources/B.swift*) exit 3;; esac\nexit "$(cat', 1)
        result, text = self.run_files(script, ['Sources/A.swift', 'Sources/B.swift'], '30', None)
        self.assertEqual([(one['file'], one['outcome']) for one in result['files']], [('Sources/A.swift', 'nothing to change'), ('Sources/B.swift', 'no report')])
        self.assertNotIn('Where the time went', text, 'only a file that did not end in its time has a cause')


class TheCauseOfALimitCase(unittest.TestCase):
    def record(self, phase: str, found: int | None = None, started: int | None = None) -> dict:
        return {'file': 'Sources/A.swift', 'seconds': 700, 'suites': 13, 'phase': phase, 'found': found, 'started': started, 'outcome': 'limit'}

    def test_each_part_of_the_run_the_time_can_end_in_has_its_own_words(self) -> None:
        self.assertEqual(AM.cause_of(self.record('not started')), 'no time was left for it')
        self.assertEqual(AM.cause_of(self.record('before mutants')), '700 s, and Muter had not found its mutants (the copy of the package and the reading of the file)')
        self.assertEqual(AM.cause_of(self.record('baseline', 27)), '27 mutants found; the build of the package and the 13 suites had not ended as the baseline run after 700 s')
        self.assertEqual(AM.cause_of(self.record('mutants', 27, 9)), '27 mutants found, the baseline run ended and 9 of them begun, in 700 s')
        self.assertEqual(AM.cause_of(self.record('mutants', 27)), '27 mutants found, the baseline run ended and none of them begun, in 700 s')

    def test_the_summary_has_a_line_for_each_file_that_did_not_end_in_its_time_and_none_for_the_rest(self) -> None:
        plan = AM.Plan(['Sources/A.swift', 'Sources/B.swift'], ['ATests'], [])
        files = [self.record('baseline', 4), {**self.record('mutants', 5, 5), 'file': 'Sources/B.swift', 'outcome': 'judged'}]
        text = AM.render(AM.result_of(plan, {'Sources/B.swift': ONE}, [{'file': 'Sources/A.swift', 'reason': 'its share of the time limit (450 s) was reached'}], 900, True, 'the time limit was reached', None, files))
        self.assertEqual([line for line in text.splitlines() if 'baseline run after' in line or 'begun' in line], ['- `Sources/A.swift`: 4 mutants found; the build of the package and the 13 suites had not ended as the baseline run after 700 s'])

    def test_a_result_with_no_records_has_none_and_the_summary_no_such_list(self) -> None:
        result = AM.result_of(AM.Plan(['Sources/A.swift'], ['ATests'], []), {}, [], 1, False, None)
        self.assertEqual(result['files'], [])
        self.assertNotIn('Where the time went', AM.render(result))


if __name__ == '__main__':
    unittest.main()
