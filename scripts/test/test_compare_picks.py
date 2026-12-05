"""The comparison of what pr.yml picked with what the old checks needed (agency#1836): the reading of check runs, the verdict, the table."""

import importlib.util
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / 'ci' / 'compare-picks.py'
SPEC = importlib.util.spec_from_file_location('compare_picks', SCRIPT)
COMPARE = importlib.util.module_from_spec(SPEC)
sys.modules[SPEC.name] = COMPARE
SPEC.loader.exec_module(COMPARE)

ALL_SKIPPED = [{'name': f'area-{area}', 'conclusion': 'skipped'} for area in COMPARE.PR_AREAS]


def run(name, conclusion='success'):
    return {'name': name, 'conclusion': conclusion}


def pr_yml(picked):
    """The check runs of pr.yml for a pick: a job per picked area, the skipped parent of each of the others."""
    return [run('changes')] + [run(f'area-{a} / test') if a in picked else run(f'area-{a}', 'skipped') for a in COMPARE.PR_AREAS]


def pr_yml_of_ten(picked):
    """The check runs of a pr.yml that calls all ten areas: a job under each job of a picked area, the skipped parent of each job of the others."""
    runs = [run('changes')]
    for area, jobs in COMPARE.AREA_JOBS.items():
        runs += [run(f'area-{job} / test') if area in picked else run(f'area-{job}', 'skipped') for job in jobs]
    return runs


class FakeRepo:
    """The API of a repository with canned answers by path."""

    def __init__(self, answers):
        self.answers, self.asked = answers, []

    def get(self, path):
        self.asked.append(path)
        return self.answers[path]

    def pages(self, path, key=None):
        self.asked.append(path)
        return self.answers[path]


class PickedByPrYmlTest(unittest.TestCase):
    def test_an_area_with_a_job_is_picked_and_a_skipped_parent_is_not(self):
        self.assertEqual(COMPARE.picked_by_pr_yml(pr_yml({'repo', 'web'})), ['repo', 'web'])

    def test_a_pick_of_nothing_is_an_empty_list_not_unknown(self):
        self.assertEqual(COMPARE.picked_by_pr_yml([run('changes')] + ALL_SKIPPED), [])

    def test_a_parent_that_ran_is_a_picked_area(self):
        runs = [run('changes')] + [run(f'area-{a}', 'success') for a in COMPARE.PR_AREAS]
        self.assertEqual(COMPARE.picked_by_pr_yml(runs), list(COMPARE.PR_AREAS))

    def test_areas_skipped_because_changes_did_not_pass_are_not_a_pick_of_nothing(self):
        for conclusion in ('cancelled', 'failure', None):
            with self.subTest(conclusion):
                self.assertIsNone(COMPARE.picked_by_pr_yml([run('changes', conclusion)] + ALL_SKIPPED))

    def test_a_head_without_changes_is_unknown(self):
        self.assertIsNone(COMPARE.picked_by_pr_yml(ALL_SKIPPED))

    def test_an_area_that_has_neither_a_job_nor_a_parent_yet_makes_it_unknown(self):
        self.assertIsNone(COMPARE.picked_by_pr_yml(pr_yml({'repo'})[:-1]))

    def test_the_old_checks_of_the_same_name_are_not_the_picks(self):
        self.assertIsNone(COMPARE.picked_by_pr_yml([run('changes'), run('repo / words'), run('web / test')]))


class TenAreasTest(unittest.TestCase):
    def test_the_areas_read_from_pr_yml_are_those_of_the_picker_and_the_first_six_are_the_old_ones(self):
        self.assertEqual(set(COMPARE.AREA_JOBS), set(COMPARE.PICK.AREAS))
        self.assertEqual(tuple(COMPARE.AREA_JOBS)[:len(COMPARE.PR_AREAS)], COMPARE.PR_AREAS)

    def test_the_areas_of_the_four_later_jobs_are_picked_by_their_jobs(self):
        runs = pr_yml_of_ten({'android', 'proofs'})
        self.assertEqual(COMPARE.picked_by_pr_yml(runs), ['android', 'proofs'])
        self.assertEqual(list(COMPARE.reported_by_pr_yml(runs)), list(COMPARE.AREA_JOBS))

    def test_an_area_is_picked_when_any_job_of_it_ran(self):
        runs = [run('changes')] + [run(f'area-{job}', 'skipped') for jobs in COMPARE.AREA_JOBS.values() for job in jobs if job != 'mutation-web']
        runs.append(run('area-mutation-web / test'))
        self.assertEqual(COMPARE.picked_by_pr_yml(runs), ['mutation'])

    def test_a_run_made_before_the_four_were_called_reports_six_areas(self):
        runs = pr_yml({'web'})
        self.assertEqual(COMPARE.reported_by_pr_yml(runs), {'repo': False, 'rust': False, 'apple': False, 'web': True, 'e2e': False, 'workflows': False})
        self.assertEqual(COMPARE.picked_by_pr_yml(runs), ['web'])

    def test_an_area_with_only_some_of_its_jobs_there_is_not_finished(self):
        runs = [each for each in pr_yml_of_ten({'android'}) if each['name'] not in ('area-desktop-installer', 'area-desktop-installer / test')]
        self.assertIsNone(COMPARE.picked_by_pr_yml(runs))

    def test_a_missing_job_of_the_first_six_is_not_finished_even_when_the_others_are_there(self):
        runs = [each for each in pr_yml_of_ten({'web'}) if each['name'] != 'area-e2e']
        self.assertIsNone(COMPARE.picked_by_pr_yml(runs))

    def test_a_ten_area_run_under_a_changes_that_failed_is_no_pick(self):
        self.assertIsNone(COMPARE.picked_by_pr_yml([run('changes', 'failure')] + pr_yml_of_ten(set())[1:]))

    def test_drift_is_read_for_the_areas_the_run_reported_on(self):
        picked = ['repo']
        old = COMPARE.Row(7, 'a1b2c3d4', picked, ['repo', 'mutation'], {})
        new = COMPARE.Row(7, 'a1b2c3d4', picked, ['repo', 'mutation'], {}, tuple(COMPARE.AREA_JOBS))
        self.assertEqual(COMPARE.drift(old), [])
        self.assertEqual(COMPARE.drift(new), ['mutation'])

    def test_compare_gives_a_row_the_areas_its_run_reported(self):
        gh = FakeRepo({'commits/h1/check-runs?per_page=100': pr_yml_of_ten({'repo'}), 'actions/runs?head_sha=h1&per_page=100': [],
                       'commits/h2/check-runs?per_page=100': pr_yml({'repo'}), 'actions/runs?head_sha=h2&per_page=100': []})
        rows = COMPARE.compare(gh, {8: ['h1', 'h2']}, lambda base, sha: ['repo', 'proofs'], lambda number: COMPARE.Base('main', 'base'))
        self.assertEqual([row.read for row in rows], [tuple(COMPARE.AREA_JOBS), COMPARE.PR_AREAS])
        self.assertEqual([COMPARE.verdict(row) for row in rows], ['drift proofs', 'ok'])


class NeededAreasTest(unittest.TestCase):
    def test_a_failing_old_check_needs_its_area(self):
        self.assertEqual(COMPARE.needed_areas([run('web / test', 'failure'), run('rust / test')], []), {'web': ['web / test']})

    def test_a_timed_out_check_counts_and_a_cancelled_one_does_not(self):
        runs = [run('rust / test', 'timed_out'), run('e2e / browser', 'cancelled')]
        self.assertEqual(COMPARE.needed_areas(runs, []), {'rust': ['rust / test']})

    def test_a_failing_check_of_pr_yml_itself_is_not_an_old_check(self):
        self.assertEqual(COMPARE.needed_areas([run('area-web / test', 'failure'), run('pr-result', 'failure')], []), {})

    def test_a_check_that_is_not_one_of_the_six_is_not_read_by_its_name(self):
        self.assertEqual(COMPARE.needed_areas([run('mutation-rust / plan', 'failure')], []), {})

    def test_an_old_workflow_that_a_path_filter_started_needs_its_area(self):
        needed = COMPARE.needed_areas([], ['android-client.yml', 'desktop-release.yml', 'mutation-web.yml', 'tla-model.yml', 'ci.yml'])
        self.assertEqual(needed, {'android': ['android-client.yml'], 'desktop': ['desktop-release.yml'], 'mutation': ['mutation-web.yml'],
                                  'proofs': ['tla-model.yml']})

    def test_every_workflow_is_one_the_picker_has_an_area_for(self):
        self.assertLessEqual(set(COMPARE.FILTERED_WORKFLOWS.values()), set(COMPARE.PICK.AREAS))
        self.assertTrue(set(COMPARE.PR_AREAS) <= set(COMPARE.PICK.AREAS))
        self.assertFalse(set(COMPARE.PR_AREAS) & set(COMPARE.FILTERED_WORKFLOWS.values()))


class VerdictTest(unittest.TestCase):
    def row(self, picked, recomputed, needed):
        return COMPARE.Row(7, 'a1b2c3d4e5f6', picked, recomputed, needed)

    def test_ok_when_everything_needed_is_selected_and_nothing_drifted(self):
        row = self.row(['repo'], ['repo', 'mutation'], {'mutation': ['mutation-rust.yml']})
        self.assertEqual((COMPARE.wrong_skips(row), COMPARE.drift(row), COMPARE.verdict(row)), ([], [], 'ok'))

    def test_a_needed_area_that_the_picker_does_not_select_is_a_wrong_skip_with_its_reason(self):
        row = self.row(['repo'], ['repo'], {'web': ['web / test'], 'repo': ['repo / words']})
        self.assertEqual(COMPARE.wrong_skips(row), ['web'])
        self.assertEqual(COMPARE.verdict(row), 'WRONG SKIP web (web / test)')

    def test_a_wrong_skip_is_judged_by_the_picker_of_today_not_by_what_ran(self):
        row = self.row([], ['web'], {'web': ['web / test']})
        self.assertEqual(COMPARE.wrong_skips(row), [])

    def test_an_area_that_ran_and_is_not_selected_today_is_drift(self):
        row = self.row(['repo', 'web'], ['repo'], {})
        self.assertEqual(COMPARE.verdict(row), 'drift web')

    def test_an_area_selected_today_that_did_not_run_is_drift(self):
        self.assertEqual(COMPARE.drift(self.row(['repo'], ['repo', 'rust'], {})), ['rust'])

    def test_an_area_outside_the_six_is_no_drift(self):
        self.assertEqual(COMPARE.drift(self.row(['repo'], ['repo', 'android', 'mutation'], {})), [])

    def test_a_row_without_the_run_or_the_change_is_not_compared(self):
        self.assertEqual(COMPARE.verdict(self.row(None, ['repo'], {})), 'not compared: pr.yml not finished or `changes` did not pass')
        self.assertEqual(COMPARE.verdict(self.row(['repo'], None, {})), 'not compared: change not readable')
        self.assertEqual(COMPARE.wrong_skips(self.row(['repo'], None, {'web': ['x']})), [])


class TableTest(unittest.TestCase):
    def test_a_row_is_written_with_the_areas_in_the_picker_order(self):
        row = COMPARE.Row(1921, '1c1e9fac0000', ['repo', 'apple'], ['repo', 'desktop', 'apple'], {'mutation': ['mutation-rust.yml'], 'desktop': ['desktop-release.yml']})
        lines = COMPARE.table([row]).splitlines()
        self.assertEqual(lines[0], '| PR | head | picked by pr.yml | picks today | needed | verdict |')
        self.assertEqual(lines[2], '| #1921 | `1c1e9fac` | repo, apple | apple, desktop, repo | desktop, mutation | WRONG SKIP mutation (mutation-rust.yml) |')

    def test_nothing_is_a_dash_and_an_unknown_is_a_question_mark(self):
        line = COMPARE.table([COMPARE.Row(2, 'ffff0000', None, [], {})]).splitlines()[2]
        self.assertEqual(line, '| #2 | `ffff0000` | ? | - | - | not compared: pr.yml not finished or `changes` did not pass |')


class ReadingGithubTest(unittest.TestCase):
    def runs(self, number, sha, created, name='pr'):
        return {'head_sha': sha, 'created_at': created, 'pull_requests': [{'number': number}], 'name': name}

    def test_the_heads_of_each_pull_request_come_oldest_first_without_repeats(self):
        listing = 'actions/workflows/pr.yml/runs?event=pull_request&per_page=100&page=%d'
        gh = FakeRepo({listing % 1: {'workflow_runs': [self.runs(5, 'new', '2'), self.runs(5, 'old', '1'), self.runs(5, 'new', '3'), self.runs(9, 'x', '1')]},
                       listing % 2: {'workflow_runs': []}})
        self.assertEqual(COMPARE.pr_yml_heads(gh, [5], None), {5: ['old', 'new']})

    def test_the_newest_pull_requests_are_the_largest_numbers(self):
        listing = 'actions/workflows/pr.yml/runs?event=pull_request&per_page=100&page=%d'
        runs = [self.runs(n, f'h{n}', str(n)) for n in (3, 10, 7, 12)]
        gh = FakeRepo({listing % 1: {'workflow_runs': runs}, listing % 2: {'workflow_runs': []}})
        self.assertEqual(COMPARE.pr_yml_heads(gh, None, 2), {10: ['h10'], 12: ['h12']})

    def test_a_pull_request_pr_yml_never_ran_on_has_no_heads(self):
        listing = 'actions/workflows/pr.yml/runs?event=pull_request&per_page=100&page=%d'
        gh = FakeRepo({listing % 1: {'workflow_runs': [self.runs(9, 'a', '1')]}, listing % 2: {'workflow_runs': []}})
        self.assertEqual(COMPARE.pr_yml_heads(gh, [4], None), {4: []})

    def test_a_run_of_a_merged_pull_request_has_none_listed_and_is_found_from_its_commit(self):
        listing = 'actions/workflows/pr.yml/runs?event=pull_request&per_page=100&page=%d'
        merged = {'head_sha': 'm1', 'head_branch': 'feat/x', 'created_at': '1', 'pull_requests': []}
        gh = FakeRepo({listing % 1: {'workflow_runs': [merged]}, listing % 2: {'workflow_runs': []},
                       'commits/m1/pulls': [{'number': 6, 'head': {'ref': 'feat/x'}}, {'number': 7, 'head': {'ref': 'other'}}]})
        self.assertEqual(COMPARE.pr_yml_heads(gh, [6, 7], None), {6: ['m1'], 7: []})

    def test_a_head_is_its_check_runs_and_the_file_names_of_its_workflow_runs(self):
        gh = FakeRepo({'commits/abc/check-runs?per_page=100': [run('changes')],
                       'actions/runs?head_sha=abc&per_page=100': [{'path': '.github/workflows/ci.yml'}, {'path': '.github/workflows/tla-model.yml@refs/pull/3/merge'}]})
        head = COMPARE.read_head(gh, 'abc')
        self.assertEqual((head.check_runs, head.workflow_files), ([run('changes')], ['ci.yml', 'tla-model.yml']))

    def test_the_base_of_a_merged_pull_request_is_the_parent_of_its_merge_and_of_an_open_one_the_branch(self):
        gh = FakeRepo({'pulls/1': {'merged_at': '2026-01-01', 'merge_commit_sha': 'm' * 40}, 'pulls/2': {'merged_at': None, 'merge_commit_sha': 'p' * 40}})
        self.assertEqual(COMPARE.base_of(gh, 1, 'origin', 'main'), COMPARE.Base('m' * 40, 'm' * 40 + '^1'))
        self.assertEqual(COMPARE.base_of(gh, 2, 'origin', 'main'), COMPARE.Base('main', 'origin/main'))

    def test_compare_reads_each_head_and_judges_it_with_the_pick_it_is_given(self):
        gh = FakeRepo({'commits/h1/check-runs?per_page=100': pr_yml({'repo'}) + [run('web / test', 'failure')],
                       'actions/runs?head_sha=h1&per_page=100': [{'path': '.github/workflows/ci.yml'}]})
        seen = []
        rows = COMPARE.compare(gh, {8: ['h1']}, lambda base, sha: seen.append((base, sha)) or ['repo'], lambda number: COMPARE.Base('main', f'base-{number}'))
        self.assertEqual(seen, [(COMPARE.Base('main', 'base-8'), 'h1')])
        self.assertEqual([COMPARE.verdict(row) for row in rows], ['WRONG SKIP web (web / test)'])


class NoRunTest(unittest.TestCase):
    def test_a_pull_request_pr_yml_never_ran_on_gets_a_row_that_says_so(self):
        rows = COMPARE.compare(FakeRepo({}), {5: []}, lambda base, sha: self.fail('no head to read'), lambda number: self.fail('no base to read'))
        self.assertEqual(COMPARE.table(rows).splitlines()[2], '| #5 | - | ? | ? | - | not compared: pr.yml never ran on it |')

    def test_it_is_a_row_beside_the_heads_of_the_others(self):
        gh = FakeRepo({'commits/h1/check-runs?per_page=100': pr_yml({'repo'}), 'actions/runs?head_sha=h1&per_page=100': []})
        rows = COMPARE.compare(gh, {5: [], 8: ['h1']}, lambda base, sha: ['repo'], lambda number: COMPARE.Base('main', 'origin/main'))
        self.assertEqual([(row.number, COMPARE.verdict(row)) for row in rows], [(5, 'not compared: pr.yml never ran on it'), (8, 'ok')])


class PickFromGitTest(unittest.TestCase):
    def git(self, folder, *args):
        env = {'GIT_CONFIG_GLOBAL': '/dev/null', 'GIT_CONFIG_SYSTEM': '/dev/null', 'PATH': '/usr/bin:/bin:/usr/local/bin:/opt/homebrew/bin'}
        config = ['-c', 'user.name=t', '-c', 'user.email=t@example.com', '-c', 'commit.gpgsign=false']
        return subprocess.run(['git', *config, *args], cwd=folder, env=env, check=True, capture_output=True, text=True).stdout.strip()

    def test_the_areas_are_those_the_picker_selects_for_the_change_between_the_two_commits(self):
        with tempfile.TemporaryDirectory() as folder:
            self.git(folder, 'init', '-q')
            (Path(folder) / 'README.md').write_text('a')
            self.git(folder, 'add', '-A')
            self.git(folder, 'commit', '-q', '-m', 'base')
            base = self.git(folder, 'rev-parse', 'HEAD')
            (Path(folder) / 'android').mkdir()
            (Path(folder) / 'android' / 'a.kt').write_text('x')
            self.git(folder, 'add', '-A')
            self.git(folder, 'commit', '-q', '-m', 'head')
            head = self.git(folder, 'rev-parse', 'HEAD')
            self.assertEqual(COMPARE.pick_from_git(folder, folder, COMPARE.Base(base, base), head), ['android'])

    def test_a_commit_git_cannot_fetch_is_not_read(self):
        with tempfile.TemporaryDirectory() as folder:
            self.git(folder, 'init', '-q')
            self.assertIsNone(COMPARE.pick_from_git(folder, folder, COMPARE.Base('main', 'main'), 'f' * 40))


if __name__ == '__main__':
    unittest.main()
