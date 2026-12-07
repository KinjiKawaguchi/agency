"""Exercise the report on disposable histories, without a network or a signing key."""

import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import textwrap
import unittest

SCRIPT = Path(__file__).resolve().parents[1] / 'ci' / 'pr_changes.py'
SPEC = importlib.util.spec_from_file_location('pr_changes', SCRIPT)
REPORT = importlib.util.module_from_spec(SPEC)
sys.modules[SPEC.name] = REPORT
SPEC.loader.exec_module(REPORT)


class ChangesTest(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.repo = Path(self.directory.name)
        self.git('init', '-q')
        self.git('config', 'user.name', 'Test')
        self.git('config', 'user.email', 'test@example.test')
        self.git('config', 'commit.gpgsign', 'false')
        self.old = b'heading\nold value\nseparator\nold tail\n'
        self.new = b'heading\nnew value\nseparator\nold tail\n'
        self.initial = self.commit({'web/value.txt': self.old}, '2026-12-01T12:00:00Z')
        self.base = self.commit({'web/value.txt': self.new}, '2026-12-02T12:00:00Z')

    def git(self, *args, env=None):
        return subprocess.check_output(['git', '-C', str(self.repo), *args],
                                       stderr=subprocess.PIPE, env=env).decode().strip()

    def commit(self, files, date='2026-12-03T12:00:00Z'):
        for name, content in files.items():
            path = self.repo / name
            path.parent.mkdir(parents=True, exist_ok=True)
            if content is None:
                path.unlink()
            else:
                path.write_bytes(content)
        self.git('add', '-A')
        self.git('commit', '-qm', 'test', env={**os.environ, 'GIT_AUTHOR_DATE': date, 'GIT_COMMITTER_DATE': date})
        return self.git('rev-parse', 'HEAD')

    def report(self, head, title='fix(web): update the value', labels=('area:web',), base=None):
        return REPORT.analyse(self.repo, base or self.base, head, title, labels)

    def test_whole_file_restoration_names_source_and_fails(self):
        report = self.report(self.commit({'web/value.txt': self.old}))
        self.assertTrue(report.failed)
        self.assertEqual([(r.path, r.commit) for r in report.reversals], [('web/value.txt', self.base)])

    def test_partial_inverse_with_an_independent_edit_fails(self):
        head = self.commit({'web/value.txt': self.old.replace(b'old tail', b'new tail')})
        report = self.report(head)
        self.assertTrue(report.failed)
        self.assertIn('line edit', report.reversals[0].reason)

    def test_normal_edit_passes(self):
        self.assertFalse(self.report(self.commit({'web/value.txt': b'heading\nthird value\n'})).failed)

    def test_revert_title_exempts_failure_but_keeps_findings_and_scope(self):
        head = self.commit({'web/value.txt': self.old})
        for title in ('revert: restore value', 'revert(web): restore value', 'Revert: restore value'):
            with self.subTest(title=title):
                report = self.report(head, title=title, labels=())
                self.assertFalse(report.failed)
                self.assertTrue(report.reversals)
                self.assertIn('missing area:web', report.warnings[0])
        self.assertTrue(self.report(head, title='fix: do not revert this').failed)

    def test_old_branch_does_not_revert_main_just_by_being_behind(self):
        self.git('checkout', '-q', self.initial)
        head = self.commit({'docs/note.md': b'a new note\n'})
        self.assertFalse(self.report(head).failed)
        self.assertEqual(self.report(head).ancestor, self.initial)

    def test_old_change_outside_three_days_is_not_reported(self):
        base = self.commit({'docs/note.md': b'note\n'}, '2026-12-07T12:00:00Z')
        head = self.commit({'web/value.txt': self.old}, '2026-12-07T13:00:00Z')
        self.assertFalse(self.report(head, base=base).failed)

    def test_recent_merge_compares_its_first_parent(self):
        self.git('checkout', '-qb', 'topic')
        self.commit({'web/new.txt': b'new feature\n'})
        self.git('checkout', '-q', self.base)
        self.git('merge', '--no-ff', '-qm', 'merge topic', 'topic', env={
            **os.environ, 'GIT_AUTHOR_DATE': '2026-12-03T12:00:00Z',
            'GIT_COMMITTER_DATE': '2026-12-03T12:00:00Z'})
        base = self.git('rev-parse', 'HEAD')
        report = self.report(self.commit({'web/new.txt': None}), base=base)
        self.assertTrue(report.failed)
        self.assertIn(base, [r.commit for r in report.reversals])

    def test_deleted_new_file_and_restored_deleted_file_are_detected(self):
        base = self.commit({'web/new.txt': b'new\n', 'web/value.txt': None})
        head = self.commit({'web/new.txt': None, 'web/value.txt': self.new})
        paths = {r.path for r in self.report(head, base=base).reversals}
        self.assertEqual(paths, {'web/new.txt', 'web/value.txt'})

    def test_a_file_deleted_and_its_lines_added_to_other_files_of_the_change_is_not_a_reversal(self):
        lines = b''.join(b'line %d of the added file\n' % number for number in range(10))
        base = self.commit({'web/split.txt': lines})
        head = self.commit({'web/split.txt': None, 'web/one.txt': lines[:len(lines) // 2], 'web/two.txt': b'  ' + lines[len(lines) // 2:].replace(b'\n', b'\n  ')})
        self.assertFalse(self.report(head, base=base).failed)

    def test_a_file_deleted_with_its_lines_gone_or_added_somewhere_else_unrelated_is_still_a_reversal(self):
        lines = b''.join(b'line %d of the added file\n' % number for number in range(10))
        base = self.commit({'web/split.txt': lines})
        head = self.commit({'web/split.txt': None, 'web/other.txt': b'something else entirely\nand more of it\n'})
        self.assertTrue(self.report(head, base=base).failed)
        head = self.commit({'web/other.txt': lines[:75]})
        self.assertTrue(self.report(head, base=base).failed, 'a third of the lines elsewhere is not a move')

    def test_most_of_the_lines_elsewhere_is_a_move_even_when_a_few_were_dropped(self):
        lines = b''.join(b'line %d of the added file\n' % number for number in range(10))
        base = self.commit({'web/split.txt': lines})
        head = self.commit({'web/split.txt': None, 'web/one.txt': b''.join(lines.splitlines(keepends=True)[:9])})
        self.assertFalse(self.report(head, base=base).failed)

    def test_lines_too_short_to_say_where_they_went_do_not_make_a_move(self):
        base = self.commit({'web/brace.txt': b'}\n)\nend\n'})
        head = self.commit({'web/brace.txt': None, 'web/other.txt': b'}\n)\nend\n'})
        self.assertTrue(self.report(head, base=base).failed)

    def test_binary_restoration_is_detected_without_line_matching(self):
        base = self.commit({'web/value.txt': b'new\0binary'})
        head = self.commit({'web/value.txt': self.new})
        self.assertTrue(self.report(head, base=base).failed)

    def test_scope_is_warning_only_and_matches_directory_boundaries(self):
        head = self.commit({'docs/a.md': b'note', 'android/a.kt': b'code', 'web-other/a': b'other'})
        report = self.report(head, labels=('area:docs',))
        self.assertFalse(report.failed)
        self.assertEqual(len(report.warnings), 2)
        self.assertTrue(any('area:android' in w for w in report.warnings))
        self.assertTrue(any('no area mapping' in w for w in report.warnings))

    def test_renamed_file_checks_both_paths(self):
        head = self.commit({'web/value.txt': None, 'docs/value.txt': self.new})
        warnings = self.report(head).warnings
        self.assertEqual(warnings, ('docs/value.txt: missing area:docs label',))

    def test_literal_and_unusual_filenames_cannot_inject_summary(self):
        name = 'web/:(glob)*\n::error::<script>.txt'
        base = self.commit({name: b'old'})
        base = self.commit({name: b'new'})
        report = self.report(self.commit({name: b'old'}), base=base)
        self.assertEqual(report.reversals[0].path, name)
        rendered = REPORT.render(report)
        self.assertNotIn('<script>', rendered)
        self.assertNotIn('\n::error::', rendered)
        self.assertIn('&lt;script&gt;', rendered)

    def test_invalid_refs_and_days_are_refused(self):
        for ref in ('--help', 'HEAD', 'a' * 40):
            with self.subTest(ref=ref), self.assertRaises((ValueError, subprocess.CalledProcessError)):
                REPORT.analyse(self.repo, ref, self.base, '', ())
        with self.assertRaises(ValueError):
            REPORT.analyse(self.repo, self.base, self.base, '', (), days=0)

    def test_event_drives_cli_and_summary_with_failure_exit(self):
        head = self.commit({'web/value.txt': self.old})
        event = self.repo / 'event.json'
        event.write_text(json.dumps({'pull_request': {
            'base': {'sha': self.base}, 'head': {'sha': head},
            'title': 'fix: value', 'labels': [{'name': 'area:web'}]}}))
        summary = self.repo / 'summary.md'
        result = subprocess.run([sys.executable, str(SCRIPT), '--repo', str(self.repo),
                                 '--event', str(event), '--summary', str(summary)], capture_output=True)
        self.assertEqual(result.returncode, 1)
        self.assertIn('FAIL', summary.read_text())
        self.assertIn('web/value.txt', summary.read_text())

    def workflow_report(self, head, base=None):
        workflow = SCRIPT.parents[2] / '.github/workflows/pr-changes.yml'
        self.assertIn('jobs:\n  pr-changes:\n', workflow.read_text())
        step = workflow.read_text().split('      - name: Report recent reversals and unlabelled areas\n')[1]
        self.assertNotIn('continue-on-error:', step)
        command = textwrap.dedent(step.split('        run: |\n')[1])
        script = self.repo / 'scripts/ci/pr_changes.py'
        script.parent.mkdir(parents=True, exist_ok=True)
        script.write_bytes(SCRIPT.read_bytes())
        event, summary = self.repo / 'event.json', self.repo / 'summary.md'
        event.write_text(json.dumps({'pull_request': {
            'base': {'sha': base or self.base}, 'head': {'sha': head},
            'title': 'fix: value', 'labels': [{'name': 'area:web'}]}}))
        result = subprocess.run(['bash', '-e', '-o', 'pipefail', '-c', command],
                                cwd=self.repo, capture_output=True, env={**os.environ,
                                'GITHUB_EVENT_PATH': str(event), 'GITHUB_STEP_SUMMARY': str(summary)})
        return result, summary.read_text()

    def test_workflow_makes_reversal_red(self):
        result, summary = self.workflow_report(self.commit({'web/value.txt': self.old}))
        self.assertEqual(result.returncode, 1)
        self.assertIn('FAIL', summary)

    def test_workflow_tolerates_missing_history_without_calling_it_a_pass(self):
        result, summary = self.workflow_report(self.base, base='a' * 40)
        self.assertEqual(result.returncode, 0)
        self.assertIn(b'::warning::', result.stdout)
        self.assertIn('ERROR', summary)
        self.assertNotIn('PASS', summary)

    def test_workflow_passes_normal_change(self):
        result, summary = self.workflow_report(self.commit({'web/value.txt': b'third value\n'}))
        self.assertEqual(result.returncode, 0)
        self.assertIn('PASS', summary)
        self.assertNotIn(b'::warning::', result.stdout)

    def test_missing_history_reports_error_not_pass(self):
        result = subprocess.run([sys.executable, str(SCRIPT), '--repo', str(self.repo),
                                 '--base', 'a' * 40, '--head', self.base], capture_output=True)
        self.assertEqual(result.returncode, 2)
        self.assertIn(b'ERROR', result.stdout)


if __name__ == '__main__':
    unittest.main()
