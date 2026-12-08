"""scripts/ci/main_reuse.py leaves an area out of main's run only when a merge train passed it on the same tree, and runs everything at any doubt (agency#3425).

The cases are a table: a pushed commit, the train runs of the last hours (each with its tree and its jobs), and what the script leaves out. A line that decides is held by
a case that fails without it (the list of mutations tried is in the pull request that added this file).
"""

from __future__ import annotations

import sys
import unittest
from datetime import datetime, timezone
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts' / 'ci'))

import main_reuse as mr  # noqa: E402

REPO = 'acme/app'
NOW = datetime(2026, 12, 7, 15, 0, tzinfo=timezone.utc)
# The tree of apple/AgencyKit at the pushed commit, as the listing of apple/ names it, and the tree of an older package.
PACKAGE, OLDER_PACKAGE = 'a' * 40, 'b' * 40


def job(area: str, conclusion: str = 'success', name: str = 'test') -> dict:
    return {'name': f'area-{area} / {name}', 'conclusion': conclusion}


def area_jobs(area: str, conclusion: str = 'success') -> list[dict]:
    """The jobs of pr.yml a run of a train has for an area of main: the models of main are two areas of a pull request (agency#3713)."""
    return [{'name': f'{pr_job} / test', 'conclusion': conclusion} for pr_job in mr.PR_JOBS_OF[area]]


def train(run_id: int, head: str, conclusion: str | None = 'success', status: str = 'completed', branch: str = 'train/1207-100000-1', event: str = 'pull_request',
          head_repo: str = REPO, created: str = '2026-12-07T14:00:00Z') -> dict:
    return {'id': run_id, 'head_sha': head, 'conclusion': conclusion, 'status': status, 'head_branch': branch, 'event': event, 'head_repository': {'full_name': head_repo}, 'created_at': created}


class World:
    """The trees of the commits and the jobs of the runs, as the API would give them."""

    def __init__(self, trees: dict[str, str], jobs: dict[int, list[dict]]) -> None:
        self.trees, self.jobs = trees, jobs

    def decide(self, runs: list[dict], tree: str = 'T') -> mr.Decision:
        return mr.decide(tree, runs, self.trees.__getitem__, self.jobs.__getitem__)


ALL_PASSED = [one for area in mr.SKIPPABLE for one in area_jobs(area)]
TREES = {'h1': 'T', 'h2': 'T', 'h3': 'OTHER'}


class WhatIsLeftOut(unittest.TestCase):
    def test_every_area_that_passed_on_the_train_of_the_same_tree_is_left_out_and_the_run_is_named(self) -> None:
        decision = World(TREES, {1: ALL_PASSED}).decide([train(1, 'h1')])
        self.assertEqual(decision.skip, mr.SKIPPABLE)
        self.assertEqual(decision.runs, (1,))

    def test_an_area_the_train_did_not_run_is_run(self) -> None:
        jobs = [one for area in mr.SKIPPABLE if area != 'e2e' for one in area_jobs(area)]
        self.assertNotIn('e2e', World(TREES, {1: jobs}).decide([train(1, 'h1')]).skip)

    def test_an_area_with_a_skipped_or_failed_or_cancelled_job_is_run(self) -> None:
        for bad in ('skipped', 'failure', 'cancelled', 'timed_out', None):
            with self.subTest(bad=bad):
                jobs = [job('rust'), job('rust', bad, 'lint'), job('web')]
                decision = World(TREES, {1: jobs}).decide([train(1, 'h1')])
                self.assertEqual(decision.skip, ('web',))

    def test_only_the_areas_that_main_may_leave_out_are_ever_left_out(self) -> None:
        jobs = ALL_PASSED + [job(area) for area in mr.NEVER_SKIPPED]
        self.assertEqual(World(TREES, {1: jobs}).decide([train(1, 'h1')]).skip, mr.SKIPPABLE)

    def test_a_job_of_another_area_with_a_name_that_starts_alike_is_not_the_area(self) -> None:
        jobs = [{'name': 'area-rust-extra / test', 'conclusion': 'success'}, job('web')]
        self.assertEqual(World(TREES, {1: jobs}).decide([train(1, 'h1')]).skip, ('web',))


class WhichTrainRunsCount(unittest.TestCase):
    def test_a_train_with_another_tree_proves_nothing(self) -> None:
        decision = World(TREES, {1: ALL_PASSED}).decide([train(1, 'h3')])
        self.assertEqual((decision.skip, decision.runs), ((), ()))

    def test_no_run_at_all_leaves_nothing_out(self) -> None:
        self.assertEqual(World(TREES, {}).decide([]).skip, ())

    def test_a_run_that_has_not_ended_leaves_nothing_out_even_when_another_of_the_tree_passed(self) -> None:
        runs = [train(1, 'h1'), train(2, 'h2', conclusion=None, status='in_progress')]
        self.assertEqual(World(TREES, {1: ALL_PASSED, 2: []}).decide(runs).skip, ())

    def test_a_run_that_failed_is_no_proof(self) -> None:
        self.assertEqual(World(TREES, {1: ALL_PASSED}).decide([train(1, 'h1', conclusion='failure')]).skip, ())

    def test_a_run_that_was_cancelled_is_no_proof(self) -> None:
        self.assertEqual(World(TREES, {1: ALL_PASSED}).decide([train(1, 'h1', conclusion='cancelled')]).skip, ())

    def test_two_runs_of_the_tree_that_disagree_on_an_area_leave_that_area_in(self) -> None:
        failed = [one for area in mr.SKIPPABLE for one in area_jobs(area, 'failure' if area == 'web' else 'success')]
        decision = World(TREES, {1: ALL_PASSED, 2: failed}).decide([train(1, 'h1'), train(2, 'h2', conclusion='failure')])
        self.assertEqual(decision.skip, tuple(area for area in mr.SKIPPABLE if area != 'web'))

    def test_a_failed_or_cancelled_or_timed_out_job_of_another_run_of_the_tree_vetoes_the_area(self) -> None:
        for bad in ('failure', 'cancelled', 'timed_out', 'startup_failure', 'action_required', 'stale'):
            with self.subTest(bad=bad):
                other = [one for area in mr.SKIPPABLE for one in area_jobs(area, bad if area == 'web' else 'success')]
                decision = World(TREES, {1: ALL_PASSED, 2: other}).decide([train(1, 'h1'), train(2, 'h2', conclusion='failure')])
                self.assertNotIn('web', decision.skip)
                self.assertIn('rust', decision.skip)

    def test_two_runs_that_agree_leave_the_area_out(self) -> None:
        decision = World(TREES, {1: ALL_PASSED, 2: ALL_PASSED}).decide([train(1, 'h1'), train(2, 'h2')])
        self.assertEqual((decision.skip, decision.runs), (mr.SKIPPABLE, (1, 2)))

    def test_a_run_the_tree_failed_in_leaves_in_only_what_failed(self) -> None:
        passed_all_but_rust = [one for area in mr.SKIPPABLE if area != 'rust' for one in area_jobs(area)]
        decision = World(TREES, {1: ALL_PASSED, 2: passed_all_but_rust}).decide([train(1, 'h1'), train(2, 'h2', conclusion='success')])
        self.assertEqual(decision.skip, mr.SKIPPABLE, 'a run that did not run an area says nothing against it')


class WhichRunsAreTrains(unittest.TestCase):
    CASES = (
        ('a train branch of this repository', {}, True),
        ('a lead train branch', {'branch': 'train/lead-1207-100000-lead'}, True),
        ('a branch of another name', {'branch': 'feat/x'}, False),
        ('a branch that has train in the middle', {'branch': 'feat/train/x'}, False),
        ('a fork with a train branch name', {'head_repo': 'mallory/app'}, False),
        ('a run that is not a pull request event', {'event': 'push'}, False),
        ('a run with no head repository', {'head_repo': ''}, False),
    )

    def test_each_case(self) -> None:
        for label, change, expected in self.CASES:
            with self.subTest(label):
                self.assertIs(mr.is_train_run(train(1, 'h1', **change), REPO), expected)


class TheStatesOfAnArea(unittest.TestCase):
    def test_each_state(self) -> None:
        self.assertEqual(mr.area_state([], 'rust'), 'none')
        self.assertEqual(mr.area_state([job('rust')], 'rust'), 'success')
        self.assertEqual(mr.area_state([job('rust'), job('rust', 'failure', 'lint')], 'rust'), 'failed')
        self.assertEqual(mr.area_state([job('rust'), job('rust', 'skipped', 'lint')], 'rust'), 'none')
        self.assertEqual(mr.area_state([job('web')], 'rust'), 'none')

    def test_the_models_of_main_are_two_areas_of_a_pull_request_and_both_must_have_passed(self) -> None:
        # agency#3713: main's proofs-tla runs the rule model's legs too, which a pull request runs as `area-proofs-tla-rules`.
        others, rules = job('proofs-tla', name='held-owner-change (others)'), job('proofs-tla-rules', name='held-owner-change (rule-breakings)')
        self.assertEqual(mr.area_state([others, rules], 'proofs-tla'), 'success')
        self.assertEqual(mr.area_state([others], 'proofs-tla'), 'none', 'the legs of the rule model did not run: main runs them')
        self.assertEqual(mr.area_state([rules], 'proofs-tla'), 'none')
        self.assertEqual(mr.area_state([others, job('proofs-tla-rules', 'failure', 'held-owner-change (rule-breakings)')], 'proofs-tla'), 'failed')
        self.assertEqual(mr.area_state([job('proofs-tla', 'failure', 'held-owner-change (others)'), rules], 'proofs-tla'), 'failed')
        self.assertEqual(mr.area_state([others, job('proofs-tla-rules', 'skipped', 'x')], 'proofs-tla'), 'none')


class Gh:
    """The API as the script reads it: commits, the runs of pr.yml, and the jobs of a run."""

    def __init__(self, trees: dict[str, str], runs: list[dict], jobs: dict[int, list[dict]], broken: str = '', caches: tuple[str, ...] = ('kani-build-Linux-X64-0.68.0-2026-W50', f'apple-package-Linux-X64-a-b-{PACKAGE}', 'playwright-debs-Linux-X64-engines-2026-W50', 'playwright-debs-Linux-X64-shell-2026-W50')) -> None:
        self.trees, self.runs, self.jobs, self.broken, self.asked, self.caches = trees, runs, jobs, broken, [], caches

    def get(self, path: str):
        self.asked.append(path)
        if self.broken and self.broken in path:
            raise RuntimeError('API error')
        if '/git/commits/' in path:
            return {'tree': {'sha': self.trees[path.rsplit('/', 1)[1]]}}
        if '/contents/apple?ref=pushed' in path:
            return [{'name': 'scripts', 'type': 'dir', 'sha': 'c' * 40}, {'name': 'AgencyKit', 'type': 'dir', 'sha': PACKAGE}, {'name': 'AgencyKit.md', 'type': 'file', 'sha': 'd' * 40}]
        assert '/workflows/pr.yml/runs?' in path and 'event=pull_request' in path, path
        return {'workflow_runs': self.runs}

    def pages(self, path: str, key: str | None = None) -> list:
        self.asked.append(path)
        if self.broken and self.broken in path:
            raise RuntimeError('API error')
        if '/actions/caches?' in path:
            prefix = path.split('key=')[1].split('&')[0]
            assert 'ref=refs/heads/main' in path
            return [{'key': key} for key in self.caches if key.startswith(prefix)]
        return self.jobs[int(path.split('/runs/')[1].split('/')[0])]


PUSH = {'EVENT_NAME': 'push', 'REPO': REPO, 'SHA': 'pushed'}


class TheRun(unittest.TestCase):
    TREES = {'pushed': 'T', 'h1': 'T', 'h3': 'OTHER'}

    def test_a_push_with_the_tree_of_a_passed_train_leaves_its_areas_out(self) -> None:
        gh = Gh(self.TREES, [train(1, 'h1'), train(9, 'h3')], {1: ALL_PASSED, 9: ALL_PASSED})
        self.assertEqual(mr.run(gh, PUSH, NOW).skip, mr.SKIPPABLE)

    def test_the_newest_runs_of_the_last_hours_are_asked_for(self) -> None:
        gh = Gh(self.TREES, [], {})
        mr.run(gh, PUSH, NOW)
        self.assertTrue(any('created=%3E%3D2026-12-07T09:00:00Z' in path for path in gh.asked), gh.asked)

    def test_only_a_push_leaves_areas_out(self) -> None:
        for event in ('workflow_dispatch', 'merge_group', 'schedule', '', 'pull_request'):
            with self.subTest(event=event):
                gh = Gh(self.TREES, [train(1, 'h1')], {1: ALL_PASSED})
                self.assertEqual(mr.run(gh, {**PUSH, 'EVENT_NAME': event}, NOW).skip, ())
                self.assertEqual(gh.asked, [], 'a run that is not a push does not even ask')

    def test_an_error_of_the_api_anywhere_leaves_nothing_out(self) -> None:
        for broken in ('/git/commits/pushed', '/workflows/pr.yml/runs', '/runs/1/jobs', '/git/commits/h1'):
            with self.subTest(broken=broken):
                gh = Gh(self.TREES, [train(1, 'h1')], {1: ALL_PASSED}, broken=broken)
                decision = mr.run(gh, PUSH, NOW)
                self.assertEqual(decision.skip, ())
                self.assertIn('could not decide', decision.notes[0])

    def test_a_commit_of_a_run_that_cannot_be_read_leaves_nothing_out(self) -> None:
        gh = Gh({'pushed': 'T'}, [train(1, 'unknown')], {1: ALL_PASSED})
        self.assertEqual(mr.run(gh, PUSH, NOW).skip, ())

    def test_the_runs_of_a_fork_or_of_another_branch_are_not_asked_about(self) -> None:
        gh = Gh(self.TREES, [train(1, 'h1', head_repo='mallory/app'), train(2, 'h1', branch='feat/x')], {1: ALL_PASSED, 2: ALL_PASSED})
        decision = mr.run(gh, PUSH, NOW)
        self.assertEqual(decision.skip, ())
        self.assertFalse(any('/jobs' in path for path in gh.asked))

    def test_an_area_with_a_cache_for_each_week_runs_while_the_week_has_no_entry(self) -> None:
        # NOW is in ISO week 50 of 2026.
        kani, apple, engines, shell = 'kani-build-Linux-X64-0.68.0-2026-W', 'apple-package-Linux-X64-a-b-', 'playwright-debs-Linux-X64-engines-2026-W', 'playwright-debs-Linux-X64-shell-2026-W'
        for caches, left_in in (((), {'proofs-kani', 'apple', 'e2e'}), ((kani + '49', apple + PACKAGE, engines + '50', shell + '50'), {'proofs-kani'}),
                                ((kani + '50', apple + OLDER_PACKAGE, engines + '50', shell + '50'), {'apple'}), ((kani + '50', apple + PACKAGE, engines + '49', shell + '50'), {'e2e'}),
                                ((kani + '50', apple + PACKAGE, engines + '50'), {'e2e'}), ((kani + '50', apple + PACKAGE, shell + '50'), {'e2e'}),
                                ((kani + '50', apple + PACKAGE, engines + '50', shell + '50'), set())):
            with self.subTest(caches=caches):
                gh = Gh(self.TREES, [train(1, 'h1')], {1: ALL_PASSED}, caches=caches)
                decision = mr.run(gh, PUSH, NOW)
                self.assertEqual(set(mr.SKIPPABLE) - set(decision.skip), left_in)
                self.assertEqual(len(decision.notes), len(left_in))

    def test_the_apple_package_is_cached_for_the_tree_of_the_package_and_not_the_week(self) -> None:
        # A build saved for an older tree is not the pushed commit's: the area runs, so that this run saves the entry the next pull request restores (agency#2400).
        week_key = 'apple-package-Linux-X64-a-b-2026-W50'
        others = ('kani-build-Linux-X64-0.68.0-2026-W50', 'playwright-debs-Linux-X64-engines-2026-W50', 'playwright-debs-Linux-X64-shell-2026-W50')
        for apple_keys, left_in in (((week_key,), {'apple'}), (('apple-package-Linux-X64-a-b-' + OLDER_PACKAGE,), {'apple'}),
                                    (('apple-package-Linux-X64-a-b-' + OLDER_PACKAGE, 'apple-package-Linux-X64-a-b-' + PACKAGE), set())):
            with self.subTest(keys=apple_keys):
                gh = Gh(self.TREES, [train(1, 'h1')], {1: ALL_PASSED}, caches=others + apple_keys)
                self.assertEqual(set(mr.SKIPPABLE) - set(mr.run(gh, PUSH, NOW).skip), left_in)

    def test_the_tree_is_the_one_the_listing_of_the_parent_names_for_the_directory_and_a_listing_that_fails_runs_everything(self) -> None:
        self.assertEqual(mr.TREE_CACHES, {'apple-package-': 'apple/AgencyKit'})
        gh = Gh(self.TREES, [train(1, 'h1')], {1: ALL_PASSED}, broken='/contents/apple')
        decision = mr.run(gh, PUSH, NOW)
        self.assertEqual(decision.skip, ())
        self.assertTrue(any('/contents/apple?ref=pushed' in path for path in gh.asked))

    def test_the_key_of_the_apple_package_build_ends_with_the_tree_that_main_reuse_asks_for(self) -> None:
        # The key the job saves and the ending the script looks for are one contract: a job that saves under another ending leaves `apple` run on every push (agency#2400).
        steps = yaml.safe_load((ROOT / '.github' / 'workflows' / 'apple.yml').read_text())['jobs']['apple-package']['steps']
        naming = next(step for step in steps if step.get('id') == 'build')
        self.assertIn(f"printf 'package=%s\\n' \"$(git rev-parse HEAD:{mr.TREE_CACHES['apple-package-']})\"", naming['run'])
        cache = next(step for step in steps if step.get('uses') == './.github/actions/cache-on-main')
        self.assertTrue(cache['with']['key'].startswith(mr.WEEKLY_CACHES['apple'][0]))
        self.assertTrue(cache['with']['key'].endswith('-${{ steps.build.outputs.package }}'))
        self.assertTrue(cache['with']['restore-keys'].strip().endswith("'apple/AgencyKit/Package.resolved') }}-"), 'the prefix a pull request falls back to has no ending')

    def test_the_prefixes_of_the_e2e_area_are_the_two_sets_its_jobs_save_on_a_hosted_runner(self) -> None:
        # A prefix no key starts with would leave the area run on every push; one that matches the other set would leave a set unsaved (agency#2400).
        text = (ROOT / '.github' / 'workflows' / 'e2e.yml').read_text().replace('${{ runner.os }}', 'Linux').replace('${{ runner.arch }}', 'X64')
        keys = {line.split('key:')[1].split()[0] for line in text.splitlines() if 'key: playwright-debs-' in line}
        self.assertEqual(len(keys), 2)
        for prefix in mr.WEEKLY_CACHES['e2e']:
            self.assertEqual(sum(key.startswith(prefix) for key in keys), 1, prefix)

    def test_the_week_of_the_year_end_is_the_one_the_cache_steps_name(self) -> None:
        # `date -u +%G-W%V`: 2026-12-31 is in week 53 of 2026, 2027-01-01 too; 2024-12-30 is in week 1 of 2025.
        for moment, week in ((datetime(2026, 12, 31, 23, 0, tzinfo=timezone.utc), '2026-W53'), (datetime(2027, 1, 1, 0, 30, tzinfo=timezone.utc), '2026-W53'),
                             (datetime(2024, 12, 30, 1, 0, tzinfo=timezone.utc), '2025-W01')):
            with self.subTest(week=week):
                gh = Gh(self.TREES, [train(1, 'h1')], {1: ALL_PASSED}, caches=(f'kani-build-Linux-X64-0.68.0-{week}', f'apple-package-Linux-X64-a-b-{PACKAGE}', f'playwright-debs-Linux-X64-engines-{week}', f'playwright-debs-Linux-X64-shell-{week}'))
                self.assertEqual(mr.run(gh, PUSH, moment).skip, mr.SKIPPABLE)

    def test_at_most_the_newest_thirty_runs_are_read(self) -> None:
        runs = [train(n, f'c{n}', created=f'2026-12-07T14:{n:02d}:00Z') for n in range(1, 41)]
        gh = Gh({'pushed': 'T', **{f'c{n}': 'OTHER' for n in range(1, 41)}}, runs, {})
        mr.run(gh, PUSH, NOW)
        asked = [path.rsplit('/', 1)[1] for path in gh.asked if '/git/commits/c' in path]
        self.assertEqual(sorted(asked), sorted(f'c{n}' for n in range(11, 41)), 'the thirty newest')


class TheSummary(unittest.TestCase):
    def test_it_names_the_train_run_and_what_ran_and_why(self) -> None:
        text = mr.summary(mr.Decision(skip=('web', 'rust'), runs=(7,)), REPO, 'abcdef1234567')
        for part in ('abcdef123', 'left out web, rust', 'https://github.com/acme/app/actions/runs/7', 'android-inbox', 'release-snapshot'):
            self.assertIn(part, text)

    def test_it_says_why_nothing_is_left_out(self) -> None:
        self.assertIn('no run of a merge train has this tree', mr.summary(mr.nothing('no run of a merge train has this tree'), REPO, 'abc'))


class TheLists(unittest.TestCase):
    def test_every_area_of_main_is_in_exactly_one_list(self) -> None:
        areas = {name for name, value in yaml.safe_load((ROOT / '.github' / 'workflows' / 'main.yml').read_text())['jobs'].items() if 'uses' in value}
        self.assertEqual(set(mr.SKIPPABLE) | set(mr.NEVER_SKIPPED), areas)
        self.assertEqual(set(mr.SKIPPABLE) & set(mr.NEVER_SKIPPED), set())
        self.assertEqual(len(mr.SKIPPABLE) + len(mr.NEVER_SKIPPED), len(areas))

    def test_every_area_that_is_never_skipped_says_why(self) -> None:
        for area, reason in mr.NEVER_SKIPPED.items():
            self.assertGreater(len(reason), 20, area)


class TheWorkflows(unittest.TestCase):
    MAIN = yaml.safe_load((ROOT / '.github' / 'workflows' / 'main.yml').read_text())
    START = yaml.safe_load((ROOT / '.github' / 'workflows' / 'main-full-start.yml').read_text())

    def test_the_first_job_reads_the_runs_and_nothing_else_and_its_failure_leaves_nothing_out(self) -> None:
        reuse = self.MAIN['jobs']['reuse']
        self.assertEqual(reuse['permissions'], {'contents': 'read', 'actions': 'read'})
        self.assertEqual(reuse['runs-on'], 'ubuntu-latest')
        self.assertEqual(reuse['outputs'], {'skip': '${{ steps.decide.outputs.skip }}'})
        self.assertIn('python3 -I -B scripts/ci/main_reuse.py', [step.get('run') for step in reuse['steps']])
        env = next(step for step in reuse['steps'] if step.get('id') == 'decide')['env']
        self.assertEqual(env['EVENT_NAME'], '${{ github.event_name }}')
        self.assertEqual(env['SHA'], '${{ github.sha }}')

    def test_the_nightly_run_is_started_by_a_clock_that_starts_main_with_night_set(self) -> None:
        on = self.START.get(True) or self.START.get('on')
        self.assertEqual(on['schedule'], [{'cron': '0 20 * * *'}])
        step = self.START['jobs']['start']['steps'][-1]['run']
        self.assertEqual(step, 'python3 -I -B scripts/ci/night_started.py || gh workflow run main.yml --repo "${REPO}" --ref main -f night=true')
        self.assertEqual(self.START['jobs']['start']['permissions'], {'actions': 'write'})
        self.assertEqual(self.START['jobs']['start']['if'], "github.ref == 'refs/heads/main'")

    def test_main_takes_the_night_input_and_a_run_that_is_not_a_push_leaves_nothing_out(self) -> None:
        on = self.MAIN.get(True) or self.MAIN.get('on')
        self.assertEqual(on['workflow_dispatch']['inputs']['night']['type'], 'boolean')
        self.assertNotIn('schedule', on, 'a clock of its own would reach the lab runners (docs/ci-runners.md): the start is main-full-start.yml')

    def test_the_issue_job_runs_only_for_the_night_and_waits_for_every_area(self) -> None:
        job = self.MAIN['jobs']['night-red']
        areas = {name for name, value in self.MAIN['jobs'].items() if 'uses' in value}
        self.assertEqual(set(job['needs']), areas | {'reuse'})
        self.assertEqual(job['if'], "${{ always() && github.event_name == 'workflow_dispatch' && inputs.night }}")
        self.assertEqual(job['permissions'], {'actions': 'read', 'issues': 'write'})
        step = job['steps'][0]
        self.assertEqual(step['if'], "${{ contains(needs.*.result, 'failure') }}")
        self.assertIn('select(.conclusion == "failure")', step['run'])


if __name__ == '__main__':
    unittest.main()
