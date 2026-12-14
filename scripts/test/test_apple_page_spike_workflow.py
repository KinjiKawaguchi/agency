"""The workflow of the Apple page spike (agency#4111) runs by hand, reads the repository only, and keeps the suite's name out of its commands."""

from __future__ import annotations

import re
import unittest
from pathlib import Path

import yaml

WORKFLOW = Path(__file__).resolve().parents[2] / '.github' / 'workflows' / 'apple-page-spike.yml'
CERTIFICATE = Path(__file__).resolve().parents[2] / '.github' / 'spike-table.crt'


def document() -> dict:
    return yaml.safe_load(WORKFLOW.read_text())


def runs(job: str) -> str:
    return '\n'.join(step['run'] for step in document()['jobs'][job]['steps'] if 'run' in step)


class ApplePageSpikeWorkflowTest(unittest.TestCase):
    def test_it_runs_by_hand_only(self) -> None:
        triggers = document().get(True, document().get('on'))
        self.assertEqual(set(triggers), {'workflow_dispatch'})

    def test_it_reads_the_repository_and_writes_nothing(self) -> None:
        self.assertEqual(document()['permissions'], {'contents': 'read'})
        for job in document()['jobs'].values():
            self.assertNotIn('permissions', job)
        self.assertNotIn('secrets', WORKFLOW.read_text())

    def test_the_suite_reaches_the_shell_through_the_environment(self) -> None:
        for job in document()['jobs']:
            self.assertNotIn('${{', runs(job), 'an expression in a command is a script injection: pass it with env')

    def test_each_job_runs_the_suite_with_the_spike_switched_on(self) -> None:
        jobs = document()['jobs']
        macos = next(step for step in jobs['macos']['steps'] if step.get('name') == 'Run the suite on macOS')
        self.assertEqual(macos['env']['AGENCY_PAGE_SPIKE'], '1')
        self.assertIn('swift test --filter "$SUITE"', macos['run'])
        ios = next(step for step in jobs['ios']['steps'] if step.get('name') == 'Run the suite in the simulator')
        self.assertEqual(ios['env']['TEST_RUNNER_AGENCY_PAGE_SPIKE'], '1')
        self.assertIn('-only-testing:"AgencyUITests/$SUITE"', ios['run'])

    def test_each_job_points_the_suites_names_at_its_resolver_before_the_suite_runs(self) -> None:
        for job in document()['jobs'].values():
            names = [step.get('name') for step in job['steps']]
            send = job['steps'][names.index("Send the suite's names to its own resolver")]
            self.assertIn('/etc/resolver/probe.example', send['run'])
            self.assertIn('nameserver 127.0.0.1', send['run'])
            self.assertIn('port 5301', send['run'])
            self.assertLess(names.index("Send the suite's names to its own resolver"), min(i for i, name in enumerate(names) if name and name.startswith('Run the suite')))

    def test_each_job_keeps_an_encrypted_table_even_when_the_suite_fails(self) -> None:
        for job, name in (('macos', 'page-spike-macos'), ('ios', 'page-spike-ios')):
            steps = document()['jobs'][job]['steps']
            encrypt = next(step for step in steps if step.get('name') == 'Encrypt the table')
            keep = next(step for step in steps if step.get('name') == 'Keep the encrypted table')
            self.assertEqual(encrypt['if'], 'always()')
            self.assertEqual(keep['if'], 'always()')
            self.assertEqual(keep['with']['name'], name)

    def test_the_table_is_encrypted_to_the_committed_certificate_before_it_is_uploaded(self) -> None:
        for job in document()['jobs'].values():
            names = [step.get('name') for step in job['steps']]
            self.assertLess(names.index('Encrypt the table'), names.index('Keep the encrypted table'))
            self.assertLess(names.index('Run the suite on macOS' if 'Run the suite on macOS' in names else 'Run the suite in the simulator'), names.index('Encrypt the table'))
            encrypt = job['steps'][names.index('Encrypt the table')]['run']
            self.assertIn('openssl cms -encrypt -aes256 -binary -outform DER', encrypt)
            self.assertIn('.github/spike-table.crt', encrypt)
            self.assertIn('rm -f "$table"', encrypt)

    def test_the_certificate_is_the_public_half_only(self) -> None:
        text = CERTIFICATE.read_text()
        self.assertTrue(text.startswith('-----BEGIN CERTIFICATE-----'))
        self.assertNotIn('PRIVATE', text)

    def test_only_the_encrypted_file_is_uploaded(self) -> None:
        for job in document()['jobs'].values():
            uploads = [step for step in job['steps'] if str(step.get('uses', '')).startswith('actions/upload-artifact')]
            self.assertEqual(len(uploads), 1)
            path = uploads[0]['with']['path']
            self.assertEqual(len(path.strip().splitlines()), 1, 'one file, and it is the encrypted one')
            self.assertTrue(path.endswith('.cms'))

    def test_no_summary_line_or_command_shows_the_table(self) -> None:
        for job in document()['jobs'].values():
            for step in job['steps']:
                lines = step.get('run', '').splitlines()
                for line in lines:
                    if 'GITHUB_STEP_SUMMARY' in line:
                        self.assertEqual(step['name'], 'Encrypt the table')
                        self.assertNotIn('$table', line)
                        self.assertNotRegex(line, r'\b(cat|head|tail|sed|grep|awk)\b')
                    if step.get('name') != 'Encrypt the table':
                        self.assertNotRegex(line, r'page-spike-(macos|ios)\.txt', 'only the encrypting step reads the table')
            self.assertNotIn('Show the table', [step.get('name') for step in job['steps']])

    def test_the_summary_says_how_many_lines_were_written_and_not_what_they_say(self) -> None:
        for job in document()['jobs'].values():
            encrypt = next(step for step in job['steps'] if step.get('name') == 'Encrypt the table')['run']
            self.assertIn('table written, encrypted, $lines lines', encrypt)
            self.assertIn('lines=$(wc -l', encrypt)
            for word in ('REACHED', 'reached', 'NOT-MEASURED'):
                self.assertNotIn(word, encrypt)

    def test_the_screen_shows_only_lines_of_fixed_shapes_and_the_exit_status(self) -> None:
        for job in document()['jobs'].values():
            run = next(step for step in job['steps'] if step.get('name', '').startswith('Run the suite'))['run']
            lines = run.splitlines()
            for line in lines:
                if '"$log"' in line and not line.startswith(('log=', 'swift test', 'xcodebuild test')) and 'grep -E' not in line:
                    self.fail(f'a command reads the log: {line}')
            shown = [line for line in lines if 'grep -E' in line]
            self.assertEqual(len(shown), 1)
            pattern = re.search(r"grep -E '([^']*)' \"\$log\" \|\| true$", shown[0]).group(1)
            alternatives = pattern.split('|^')
            self.assertEqual(len(alternatives), 3, 'the verdict of the test run, the verdict of the build tool, the suite\'s count of lines')
            for alternative in alternatives:
                alternative = alternative if alternative.startswith('^') else '^' + alternative
                self.assertTrue(alternative.endswith('$'), 'every shape is anchored at both ends')
                self.assertNotRegex(alternative, r'\.\*|\.\+|\(\.|\[\^[^ ]', 'a shape holds no free text')
            self.assertIn('echo "exit status: $status"', run)
            self.assertNotIn('tail', run)

    def test_the_whole_log_is_encrypted_with_the_table_and_then_removed(self) -> None:
        for job in document()['jobs'].values():
            encrypt = next(step for step in job['steps'] if step.get('name') == 'Encrypt the table')['run']
            self.assertLess(encrypt.index('cat "$table"'), encrypt.index('cat "$log"'))
            self.assertLess(encrypt.index('cat "$log"'), encrypt.index('openssl cms -encrypt'))
            self.assertIn('-in "$bundle"', encrypt)
            self.assertIn('> "$bundle"', encrypt)
            self.assertLess(encrypt.index('openssl cms -encrypt'), encrypt.index('rm -f "$table" "$log" "$bundle"'))
            self.assertIn('openssl version', encrypt)

    def test_the_log_is_printed_between_stop_commands(self) -> None:
        for job in document()['jobs']:
            self.assertIn('::stop-commands::', runs(job))


if __name__ == '__main__':
    unittest.main()
