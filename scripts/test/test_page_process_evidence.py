"""What is kept of the end of the page probe's app (scripts/ci/page_process_evidence.py, apple-page-tests.yml, agency#5106): which files, which reports, and the one line that names the cause."""

from __future__ import annotations

import importlib.util
import json
import os
import tempfile
import unittest
import unittest.mock
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def load():
    spec = importlib.util.spec_from_file_location('page_process_evidence', ROOT / 'scripts' / 'ci' / 'page_process_evidence.py')
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


EVIDENCE = load()


def report(exception: dict | None = None, termination: dict | None = None) -> str:
    return 'header line\n' + json.dumps({'exception': exception, 'termination': termination})


class Reports(unittest.TestCase):
    def test_the_reports_of_the_last_forty_minutes_are_found_by_their_suffix_oldest_first(self):
        with tempfile.TemporaryDirectory() as folder:
            directory = Path(folder)
            now = 100_000.0
            ages = {'b.ips': 10.0, 'a.crash': 2400.0, 'c.diag': 5.0, 'd.spin': 1.0, 'old.ips': 2401.0, 'other.txt': 1.0}
            for name, age in ages.items():
                (directory / name).write_text('x')
                os.utime(directory / name, (now - age, now - age))
            self.assertEqual([path.name for path in EVIDENCE.reports_in_window(directory, now)], ['a.crash', 'b.ips', 'c.diag', 'd.spin'])
            self.assertEqual([path.name for path in EVIDENCE.reports_in_window(directory, now, 6.0)], ['c.diag', 'd.spin'])
            self.assertEqual(EVIDENCE.reports_in_window(directory / 'none', now), [])

    def test_a_report_is_read_up_to_its_cap(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / 'big.ips'
            path.write_text('a' * (EVIDENCE.MOST_BYTES + 10))
            self.assertEqual(len(EVIDENCE.read_capped(path)), 2_000_000)


class Commands(unittest.TestCase):
    def test_a_command_gives_its_output_up_to_the_cap_and_a_command_that_cannot_run_gives_its_name(self):
        seen = {}

        def run(command, **kwargs):
            seen.update(command=command, **kwargs)
            return unittest.mock.Mock(stdout='x' * (EVIDENCE.MOST_BYTES + 5))

        self.assertEqual(len(EVIDENCE.command_text(['c'], run)), 2_000_000)
        self.assertEqual((seen['command'], seen['timeout'], seen['capture_output'], seen['text']), (['c'], 120, True, True))
        self.assertEqual(EVIDENCE.command_text(['c'], lambda *a, **k: unittest.mock.Mock(stdout=None)), '')

        def missing(*args, **kwargs):
            raise FileNotFoundError('c')

        def times_out(*args, **kwargs):
            raise EVIDENCE.subprocess.TimeoutExpired('c', 1)

        self.assertEqual(EVIDENCE.command_text(['c'], missing), 'could not be run: FileNotFoundError\n')
        self.assertEqual(EVIDENCE.command_text(['c'], times_out), 'could not be run: TimeoutExpired\n')

    def test_the_processes_are_the_header_and_the_ten_largest_and_nothing_of_their_arguments_is_asked(self):
        listing = '\n'.join(f'row {n}' for n in range(30))
        self.assertEqual(EVIDENCE.largest_processes(listing).splitlines(), [f'row {n}' for n in range(11)])
        command = EVIDENCE.commands('UDID')['processes.txt']
        self.assertEqual(command, ['ps', '-Axmo', 'pid,rss,%cpu,comm'])
        self.assertNotIn('args', ' '.join(command))

    def test_the_simulator_is_asked_for_forty_minutes_of_the_probe_and_the_processes_around_it(self):
        everything = EVIDENCE.commands('UDID')
        self.assertEqual(everything['simulator-log.txt'][:5], ['xcrun', 'simctl', 'spawn', 'UDID', 'log'])
        command = everything['simulator-log.txt']
        self.assertEqual(command[command.index('--last') + 1], '40m')
        for word in ('pageprobe', 'com.apple.WebKit', 'SpringBoard', 'runningboardd', 'launchd_sim'):
            self.assertIn(word, command[-1])
        host = everything['host-log.txt']
        self.assertEqual(host[host.index('--last') + 1], '40m')
        self.assertIn('jetsam', host[-1])
        self.assertEqual(sorted(everything), ['host-log.txt', 'memory-pressure.txt', 'memory.txt', 'processes.txt', 'runtimes.txt', 'simulator-log.txt', 'simulators.txt', 'system.txt'])


class Collect(unittest.TestCase):
    def test_every_answer_and_every_report_of_the_window_is_a_file_of_the_folder(self):
        with tempfile.TemporaryDirectory() as folder:
            reports = Path(folder) / 'reports'
            reports.mkdir()
            now = 100_000.0
            (reports / 'pageprobe.ips').write_text('report text')
            os.utime(reports / 'pageprobe.ips', (now - 5, now - 5))
            (reports / 'old.ips').write_text('old')
            os.utime(reports / 'old.ips', (now - 9000, now - 9000))
            out = Path(folder) / 'out' / 'evidence'

            def run(command, **kwargs):
                return unittest.mock.Mock(stdout=' '.join(command) + '\n' + '\n'.join(f'p{n}' for n in range(30)))

            EVIDENCE.collect('UDID', out, now, reports, run)
            self.assertTrue(out.is_dir(), 'a folder that is not there is made, with the ones above it')
            written = EVIDENCE.collect('UDID', out, now, reports, run)
            self.assertEqual(written, [*EVIDENCE.commands('UDID'), 'report-pageprobe.ips'])
            self.assertEqual(sorted(path.name for path in out.iterdir()), sorted(written))
            self.assertEqual((out / 'report-pageprobe.ips').read_text(), 'report text')
            self.assertIn('xcrun simctl spawn UDID log show', (out / 'simulator-log.txt').read_text())
            self.assertEqual(len((out / 'processes.txt').read_text().splitlines()), EVIDENCE.MOST_PROCESSES + 1)
            self.assertEqual(len((out / 'memory.txt').read_text().splitlines()), 31)

    def test_main_needs_two_arguments_and_names_what_it_kept(self):
        with unittest.mock.patch('sys.stderr') as error:
            self.assertEqual(EVIDENCE.main(['x']), 2)
        self.assertIn('page_process_evidence.py <udid> <folder>', ''.join(call.args[0] for call in error.write.call_args_list))
        with tempfile.TemporaryDirectory() as folder, unittest.mock.patch.object(EVIDENCE, 'collect', return_value=['a', 'b']) as collect, unittest.mock.patch('builtins.print') as shown:
            self.assertEqual(EVIDENCE.main(['x', 'UDID', folder]), 0)
        self.assertEqual(collect.call_args.args[:2], ('UDID', Path(folder)))
        self.assertEqual(collect.call_args.args[3], Path.home() / 'Library' / 'Logs' / 'DiagnosticReports')
        shown.assert_called_once_with('kept 2 files: a b')


class Cause(unittest.TestCase):
    def test_a_report_of_the_probe_gives_its_exception_signal_and_why_it_ended(self):
        text = report({'type': 'EXC_BAD_ACCESS', 'signal': 'SIGSEGV'}, {'indicator': 'Segmentation fault'})
        self.assertEqual(EVIDENCE.cause_of_end({'pageprobe-1.ips': text}, []), 'a report of the probe (pageprobe-1.ips): EXC_BAD_ACCESS, SIGSEGV, Segmentation fault')
        self.assertEqual(EVIDENCE.describe_report('r', report(None, {'reason': 'killed'})), 'a report of the probe (r): killed')
        self.assertEqual(EVIDENCE.describe_report('r', report({'type': 'T'}, {'indicator': 'I', 'reason': 'R'})), 'a report of the probe (r): T, I')

    def test_a_report_whose_json_has_many_lines_is_read_from_its_second_line_on(self):
        text = 'header\n' + json.dumps({'exception': {'type': 'T'}, 'termination': {'reason': 'R'}}, indent=2)
        self.assertEqual(EVIDENCE.describe_report('r', text), 'a report of the probe (r): T, R')

    def test_a_report_that_is_not_readable_says_so_and_does_not_fail(self):
        for text in ('only a header', 'h\nnot json', 'h\n[1, 2]', 'h\n{"exception": "x", "termination": 3}', ''):
            with self.subTest(text=text):
                self.assertEqual(EVIDENCE.describe_report('r', text), 'a report of the probe (r): its words could not be read')

    def test_the_reports_are_read_most_telling_first(self):
        probe = report({'type': 'E'})
        jetsam = {'JetsamEvent-1.ips': 'victim pageprobe'}
        other = {'WebContent-1.ips': 'x'}
        self.assertEqual(EVIDENCE.cause_of_end({**other, **jetsam, 'pageprobe-2.ips': probe}, ['pageprobe: line']), 'a report of the probe (pageprobe-2.ips): E')
        self.assertEqual(EVIDENCE.cause_of_end({**other, **jetsam}, ['pageprobe: line']), 'a memory kill report (JetsamEvent-1.ips) names the probe')
        self.assertEqual(EVIDENCE.cause_of_end({'JetsamEvent-2.ips': 'others only'}, []), 'a memory kill report (JetsamEvent-2.ips) does not name the probe')
        self.assertEqual(EVIDENCE.cause_of_end(other, ['pageprobe: line']), 'a report of another process (WebContent-1.ips) was written while the probe ran')

    def test_without_a_report_the_last_line_of_the_probe_in_the_log_is_the_cause_and_without_that_nothing_was_kept(self):
        log = ['pageprobe: first', 'springboard: x', 'pageprobe:  last  ', 'springboard: y']
        self.assertEqual(EVIDENCE.cause_of_end({}, log), 'the simulator log ends with: pageprobe:  last')
        self.assertEqual(EVIDENCE.cause_of_end({}, ['springboard: y']), EVIDENCE.NOTHING_KEPT)
        self.assertEqual(EVIDENCE.cause_of_end({}, []), 'nothing was kept of how the app ended')


if __name__ == '__main__':
    unittest.main()
