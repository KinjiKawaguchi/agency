"""The rules for jobs on the self-hosted runners (self_hosted_routing.py) hold for the workflows of the repository, and the rules see what they are meant to see (#2201)."""

import pathlib
import subprocess
import tempfile
import unittest
from unittest import mock

import yaml

from self_hosted_routing import Workflows, load_workflows, this_repository

WORKFLOW_DIR = pathlib.Path(__file__).resolve().parents[2] / '.github' / 'workflows'
READ = {'contents': 'read'}
RUNNER = '${{ vars.LINUX_RUNNER }}'


def job(**more: object) -> dict:
    return {'runs-on': RUNNER, 'steps': [{'run': 'echo hi'}], **more}


def doc(on: object, jobs: dict, **more: object) -> dict:
    return {'on': on, 'permissions': READ, 'jobs': jobs, **more}


def call(workflow: str, **more: object) -> dict:
    return {'uses': f'./.github/workflows/{workflow}', **more}


def problems(documents: dict, repository: str | None = 'owner/repo') -> list[str]:
    return Workflows(documents, repository).problems()


def one(on: object, a_job: dict | None = None, **more: object) -> list[str]:
    return problems({'w.yml': doc(on, {'j': a_job or job()}, **more)})


class TheWorkflowsOfTheRepository(unittest.TestCase):
    def test_no_job_that_can_run_self_hosted_breaks_a_rule(self) -> None:
        self.assertEqual(problems(load_workflows(WORKFLOW_DIR), this_repository()), [])

    def test_both_extensions_are_loaded_and_judged(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            for name in ('a.yml', 'b.yaml'):
                (pathlib.Path(directory) / name).write_text(yaml.safe_dump(doc('schedule', {'j': job()})))
            (pathlib.Path(directory) / 'c.txt').write_text('on: schedule')
            documents = load_workflows(pathlib.Path(directory))
        self.assertEqual(sorted(documents), ['a.yml', 'b.yaml'])
        self.assertEqual(len(problems(documents)), 2)


class Triggers(unittest.TestCase):
    def test_the_allowed_events_alone_and_together(self) -> None:
        for on in ({'push': None}, {'merge_group': None}, {'pull_request': None}, {'workflow_dispatch': None}, 'push', ['push', 'pull_request'],
                   {'push': None, 'merge_group': None, 'pull_request': None, 'workflow_dispatch': None}):
            self.assertEqual(one(on), [], on)

    def test_any_other_event_is_a_problem_alone_or_among_the_allowed(self) -> None:
        for on in ({'schedule': None}, {'release': None}, 'workflow_run', ['push', 'schedule'], {'push': None, 'release': None}, {'workflow_call': None}):
            self.assertEqual(len(one(on)), 1, on)

    def test_no_event_at_all_is_a_problem(self) -> None:
        self.assertEqual(len(problems({'w.yml': {'permissions': READ, 'jobs': {'j': job()}}})), 1)


class ReusableWorkflows(unittest.TestCase):
    def caller(self, on: object, **more: object) -> dict:
        return doc(on, {'c': call('callee.yml', **more)})

    def test_a_reusable_workflow_qualifies_when_every_caller_does(self) -> None:
        both = {'callee.yml': doc('workflow_call', {'j': job()}), 'a.yml': self.caller('push'), 'b.yml': self.caller({'pull_request': None, 'workflow_dispatch': None})}
        self.assertEqual(problems(both), [])

    def test_one_caller_that_does_not_qualify_is_a_problem(self) -> None:
        for bad in ('schedule', 'workflow_run', {'push': None, 'schedule': None}):
            documents = {'callee.yml': doc('workflow_call', {'j': job()}), 'a.yml': self.caller('push'), 'b.yml': self.caller(bad)}
            self.assertEqual(len(problems(documents)), 1, bad)

    def test_a_reusable_workflow_nobody_calls_is_a_problem(self) -> None:
        self.assertEqual(len(problems({'callee.yml': doc('workflow_call', {'j': job()})})), 1)

    def test_the_callers_are_followed_up_the_chain(self) -> None:
        chain = {'leaf.yml': doc('workflow_call', {'j': job()}), 'mid.yml': doc('workflow_call', {'m': call('leaf.yml')}), 'top.yml': doc('push', {'t': call('mid.yml')})}
        self.assertEqual(problems(chain), [])
        chain['top.yml'] = doc('schedule', {'t': call('mid.yml')})
        self.assertEqual(len(problems(chain)), 1)

    def test_a_workflow_that_calls_itself_in_a_circle_is_a_problem(self) -> None:
        circle = {'a.yml': doc('workflow_call', {'j': job(), 'c': call('b.yml')}), 'b.yml': doc('workflow_call', {'c': call('a.yml')})}
        self.assertTrue(problems(circle))

    def test_a_reusable_workflow_that_also_runs_on_push_still_needs_its_callers(self) -> None:
        documents = {'callee.yml': doc(['push', 'workflow_call'], {'j': job()}), 'b.yml': self.caller('schedule')}
        self.assertEqual(len(problems(documents)), 1)


class CallsByFullName(unittest.TestCase):
    def test_a_workflow_of_this_repository_called_by_its_full_name_is_a_call(self) -> None:
        for uses in ('owner/repo/.github/workflows/callee.yml@main', 'Owner/Repo/.github/workflows/callee.yml@0123abcd'):
            callee = doc('workflow_call', {'j': job()})
            self.assertEqual(problems({'callee.yml': callee, 'a.yml': doc('push', {'c': {'uses': uses}})}), [], uses)
            for bad in ('pull_request_target', 'schedule'):
                self.assertEqual(len(problems({'callee.yml': callee, 'a.yml': doc('push', {'c': call('callee.yml')}), 'b.yml': doc(bad, {'c': {'uses': uses}})})), 1, (uses, bad))

    def test_secrets_passed_by_a_call_by_full_name_are_judged_too(self) -> None:
        for secrets in ('inherit', {'T': 'x'}):
            documents = {'callee.yml': doc('workflow_call', {'j': job()}),
                         'a.yml': doc('push', {'c': {'uses': 'owner/repo/.github/workflows/callee.yml@main', 'secrets': secrets}})}
            self.assertEqual(len(problems(documents)), 1, secrets)

    def test_a_workflow_of_another_name_is_not_taken_for_ours(self) -> None:
        documents = {'callee.yml': doc('workflow_call', {'j': job()}), 'a.yml': doc('push', {'c': call('callee.yml')}),
                     'b.yml': doc('schedule', {'c': {'uses': 'owner/repo/.github/workflows/other.yml@main', 'secrets': 'inherit'}})}
        self.assertEqual(problems(documents), [])


class CallsOfAnotherRepository(unittest.TestCase):
    """A reusable workflow of another repository (the same owner's, say) runs on the caller's runners and can name any label: its call is judged as reaching one."""

    OTHER = 'owner/other/.github/workflows/build.yml@main'

    def one_call(self, on: object = 'push', permissions: object = READ, **call_more: object) -> list[str]:
        return problems({'a.yml': doc(on, {'c': {'uses': self.OTHER, **call_more}}, permissions=permissions)})

    def test_the_case_that_got_through(self) -> None:
        # a push workflow with contents and id-token write, calling another repository's workflow with secrets: inherit; there is no local build.yml
        found = self.one_call(permissions={'contents': 'write', 'id-token': 'write'}, secrets='inherit')
        self.assertEqual(len(found), 2, found)
        self.assertTrue(any('secrets: inherit' in problem for problem in found))
        self.assertTrue(any('not read-only' in problem for problem in found))

    def test_a_clean_call_passes(self) -> None:
        self.assertEqual(self.one_call(), [])
        self.assertEqual(self.one_call(secrets={}), [])
        self.assertEqual(self.one_call(on={'pull_request': None, 'workflow_dispatch': None}), [])

    def test_each_part_is_judged(self) -> None:
        self.assertEqual(len(self.one_call(secrets='inherit')), 1)
        self.assertEqual(len(self.one_call(secrets={'T': 'x'})), 1)
        for permissions in ({'contents': 'write'}, {'id-token': 'write'}, 'write-all', None):
            documents = {'a.yml': doc('push', {'c': {'uses': self.OTHER}})}
            if permissions is None:
                del documents['a.yml']['permissions']
            else:
                documents['a.yml']['permissions'] = permissions
            self.assertEqual(len(problems(documents)), 1, permissions)
        for bad in ('schedule', 'workflow_run', 'pull_request_target', {'push': None, 'schedule': None}):
            self.assertEqual(len(self.one_call(on=bad)), 1, bad)

    def test_the_grant_of_the_call_wins_over_the_workflow_one(self) -> None:
        wide_workflow = doc('push', {'c': {'uses': self.OTHER, 'permissions': READ}}, permissions={'contents': 'write'})
        self.assertEqual(problems({'a.yml': wide_workflow}), [])
        wide_call = doc('push', {'c': {'uses': self.OTHER, 'permissions': {'contents': 'write'}}}, permissions=READ)
        self.assertEqual(len(problems({'a.yml': wide_call})), 1)

    def test_a_call_by_a_name_that_only_starts_like_this_repository_is_external(self) -> None:
        uses = 'owner/repo-two/.github/workflows/callee.yml@main'
        documents = {'callee.yml': doc('workflow_call', {'j': job()}), 'a.yml': doc('push', {'c': {'uses': uses, 'secrets': 'inherit'}}),
                     'b.yml': doc('push', {'c': call('callee.yml')})}
        self.assertEqual(len(problems(documents)), 1)

    def test_when_the_repository_is_not_known_every_call_by_full_name_is_external(self) -> None:
        documents = {'a.yml': doc('push', {'c': {'uses': 'owner/repo/.github/workflows/callee.yml@main', 'secrets': 'inherit'}})}
        self.assertEqual(len(problems(documents, None)), 1)

    def test_a_call_of_another_repository_does_not_make_a_local_file_of_that_name_its_callee(self) -> None:
        documents = {'callee.yml': doc('workflow_call', {'j': job()}), 'a.yml': doc('push', {'c': call('callee.yml')}),
                     'b.yml': doc('schedule', {'c': {'uses': 'owner/other/.github/workflows/callee.yml@main'}})}
        self.assertEqual(len(problems(documents)), 1)                      # b.yml's own call, and nothing for callee.yml

    def test_the_name_of_this_repository_is_compared_without_case(self) -> None:
        documents = {'callee.yml': doc('workflow_call', {'j': job()}), 'a.yml': doc('push', {'c': {'uses': 'owner/repo/.github/workflows/callee.yml@main', 'secrets': 'inherit'}})}
        self.assertEqual(len(problems(documents, 'Owner/Repo')), 1)         # a local call that passes secrets to a self-hosted job: one problem, not two
        self.assertEqual(len(problems(documents, 'owner/repo')), 1)

    def test_a_local_call_is_not_external(self) -> None:
        self.assertEqual(problems({'callee.yml': doc('workflow_call', {'j': {'runs-on': 'ubuntu-latest'}}), 'a.yml': doc('schedule', {'c': call('callee.yml', secrets='inherit')})}), [])


class Steps(unittest.TestCase):
    def test_a_container_or_services_is_a_problem(self) -> None:
        self.assertEqual(len(one('push', job(container='x'))), 1)
        self.assertEqual(len(one('push', job(services={}))), 1)

    def test_a_step_with_docker_sudo_or_apt_is_a_problem(self) -> None:
        for step in ('docker run x', 'sudo make', 'apt-get install y', 'apt update'):
            self.assertEqual(len(one('push', job(steps=[{'run': step}]))), 1, step)
        self.assertEqual(len(one('push', job(steps=[{'uses': 'docker/build-push-action@v6'}]))), 1)

    def test_a_hosted_job_is_left_alone(self) -> None:
        hosted = {'runs-on': 'ubuntu-latest', 'container': 'x', 'steps': [{'run': 'sudo docker run x'}], 'permissions': {'contents': 'write'}}
        self.assertEqual(one('schedule', hosted), [])


class WhichJobsAreJudged(unittest.TestCase):
    """A job is judged unless its runs-on is plainly a GitHub-hosted label: everything else counts as self-hosted."""

    def judged(self, runs_on: object, **more: object) -> bool:
        # a workflow that is triggered by something not allowed: whatever is judged is reported
        return bool(one('schedule', {'runs-on': runs_on, 'steps': [], 'permissions': {}, **more}))

    def test_literal_hosted_labels_are_not_judged(self) -> None:
        for label in ('ubuntu-latest', 'ubuntu-24.04', 'ubuntu-24.04-arm', 'windows-2022', 'macos-14', 'macos-latest', 'xcode-27', 'xcode-27-xlarge', 'UBUNTU-LATEST', ['ubuntu-latest'], ['ubuntu-24.04', 'ubuntu-latest']):
            self.assertFalse(self.judged(label), label)

    def test_every_other_label_is_judged(self) -> None:
        for label in ('self-hosted', ['Linux', 'X64'], ['self-hosted', 'Linux', 'X64'], 'freccia-linux', 'Freccia-Linux', 'FRECCIA-LINUX', ['ubuntu-latest', 'self-hosted'],
                      'linux', 'custom', 'ubuntu', 'ubuntu-', 'xcode', 'xcode-', '', '${{ vars.LINUX_RUNNER }}', '${{ inputs.runner }}', '${{ matrix }}', 'ubuntu-latest ', {'group': 'x'},
                      {'group': 'x', 'labels': ['ubuntu-latest']}, 5, None, ['ubuntu-latest', 5]):
            self.assertTrue(self.judged(label), label)

    def test_a_matrix_is_judged_by_its_values(self) -> None:
        reference = '${{ matrix.r }}'
        for matrix in ({'r': ['ubuntu-24.04', 'windows-2022']}, {'include': [{'r': 'ubuntu-24.04'}, {'r': 'ubuntu-24.04-arm', 'arch': 'arm64'}]},
                       {'r': ['ubuntu-latest'], 'include': [{'r': 'macos-14'}]}):
            self.assertFalse(self.judged(reference, strategy={'matrix': matrix}), matrix)
        for matrix in ({'r': ['freccia-linux']}, {'r': ['ubuntu-latest', 'freccia-linux']}, {'include': [{'r': 'freccia-linux'}]}, {'r': ['ubuntu-latest'], 'include': [{'r': 'self-hosted'}]},
                       {'other': ['ubuntu-latest']}, {'r': '${{ fromJSON(inputs.list) }}'}, '${{ fromJSON(inputs.m) }}', {'r': ['ubuntu-latest'], 'include': '${{ x }}'}, {}, {'r': []}):
            self.assertTrue(self.judged(reference, strategy={'matrix': matrix}), matrix)
        self.assertTrue(self.judged(reference))                                 # no strategy at all
        self.assertTrue(self.judged(reference, strategy='${{ x }}'))
        self.assertTrue(self.judged(['ubuntu-latest', reference], strategy={'matrix': {'r': ['freccia-linux']}}))

    def test_a_judged_job_in_a_workflow_with_a_forbidden_trigger_or_shape_is_a_problem(self) -> None:
        for runs_on in ('self-hosted', ['Linux', 'X64'], '${{ matrix.r }}', 'Freccia-Linux', '${{ inputs.r }}'):
            bad = {'runs-on': runs_on, 'steps': [{'run': 'sudo make'}], 'container': 'x', 'permissions': {'contents': 'write', 'id-token': 'write'},
                   'strategy': {'matrix': {'r': ['freccia-linux']}}}
            self.assertGreaterEqual(len(one({'pull_request_target': None, 'workflow_run': None}, bad)), 4, runs_on)


class ReleaseJobs(unittest.TestCase):
    def test_the_release_and_publish_jobs_stay_hosted(self) -> None:
        for name, job_id in (('release-android.yml', 'build'), ('release-desktop.yml', 'crate'), ('release-desktop.yml', 'sign-windows'), ('release-android.yaml', 'build'),
                             ('android-play-internal.yml', 'verify'), ('repo.yml', 'release-snapshot'), ('release-sbom.yml', 'sbom'), ('release-resolve-ref.yml', 'any'),
                             ('release-snapshot.yml', 'any')):
            self.assertEqual(len(problems({name: doc('push', {job_id: job()})})), 1, (name, job_id))

    def test_other_jobs_of_those_workflows_and_the_same_job_id_elsewhere_are_not_named(self) -> None:
        self.assertEqual(problems({'release-android.yml': doc('push', {'other': job()})}), [])
        self.assertEqual(problems({'other.yml': doc('push', {'build': job()})}), [])


class TheToken(unittest.TestCase):
    def test_declared_read_only_is_allowed_and_anything_else_is_not(self) -> None:
        for permissions in ('read-all', {}, {'contents': 'read', 'actions': 'none'}, {'id-token': 'none'}):
            self.assertEqual(one('push', job(permissions=permissions)), [], permissions)
        for permissions in ('write-all', {'contents': 'write'}, {'pull-requests': 'write'}, {'actions': 'write'}, {'contents': 'read', 'checks': 'write'},
                            {'id-token': 'write'}, {'id-token': 'read'}, {'contents': 'maybe'}, ['contents'], 5):
            self.assertEqual(len(one('push', job(permissions=permissions))), 1, permissions)

    def test_not_declared_anywhere_is_a_problem_and_the_workflow_level_counts(self) -> None:
        self.assertEqual(len(problems({'w.yml': {'on': 'push', 'jobs': {'j': job()}}})), 1)
        self.assertEqual(problems({'w.yml': {'on': 'push', 'permissions': READ, 'jobs': {'j': job()}}}), [])
        self.assertEqual(len(one('push', permissions={'contents': 'write'})), 1)

    def test_the_job_declaration_wins_over_the_workflow_one(self) -> None:
        self.assertEqual(one('push', job(permissions=READ), permissions={'contents': 'write'}), [])
        self.assertEqual(len(one('push', job(permissions={'contents': 'write'}), permissions=READ)), 1)


class TheGrantOfTheCall(unittest.TestCase):
    """A reusable job's token is capped by the caller's grant, and a reusable workflow with no permissions block inherits the caller's."""

    def reusable(self, **more: object) -> dict:
        return {'on': 'workflow_call', 'jobs': {'j': job()}, **more}

    def test_a_reusable_workflow_without_permissions_takes_the_callers(self) -> None:
        for granted, wanted in ((READ, 0), ('read-all', 0), ({'contents': 'write'}, 1), ({'id-token': 'write'}, 1), (None, 1)):
            caller = doc('push', {'c': call('callee.yml')}, **({'permissions': granted} if granted is not None else {}))
            if granted is None:
                del caller['permissions']
            self.assertEqual(len(problems({'callee.yml': self.reusable(), 'a.yml': caller})), wanted, granted)

    def test_the_grant_on_the_call_wins_over_the_callers_workflow_one(self) -> None:
        wide = doc('push', {'c': call('callee.yml', permissions=READ)}, permissions={'contents': 'write'})
        self.assertEqual(problems({'callee.yml': self.reusable(), 'a.yml': wide}), [])
        narrow_job_wide_call = doc('push', {'c': call('callee.yml', permissions={'contents': 'write'})}, permissions=READ)
        self.assertEqual(len(problems({'callee.yml': self.reusable(), 'a.yml': narrow_job_wide_call})), 1)

    def test_every_caller_is_judged(self) -> None:
        good = doc('push', {'c': call('callee.yml')})
        bad = doc('pull_request', {'c': call('callee.yml')}, permissions={'contents': 'write'})
        self.assertEqual(len(problems({'callee.yml': self.reusable(), 'a.yml': good, 'b.yml': bad})), 1)

    def test_an_undeclared_call_in_a_reusable_workflow_looks_to_its_own_callers(self) -> None:
        mid = {'on': 'workflow_call', 'jobs': {'m': call('leaf.yml')}}
        leaf = self.reusable()
        for granted, wanted in ((READ, 0), ({'contents': 'write'}, 1)):
            top = doc('push', {'t': call('mid.yml')}, permissions=granted)
            self.assertEqual(len(problems({'leaf.yml': leaf, 'mid.yml': mid, 'top.yml': top})), wanted, granted)

    def test_a_reusable_workflow_that_declares_its_own_read_only_permissions_is_not_asked_about_the_callers(self) -> None:
        caller = doc('push', {'c': call('callee.yml')}, permissions={'contents': 'write'})
        self.assertEqual(problems({'callee.yml': self.reusable(permissions=READ), 'a.yml': caller}), [])

    def test_a_reusable_workflow_that_declares_a_write_scope_is_a_problem_whatever_the_caller_grants(self) -> None:
        caller = doc('push', {'c': call('callee.yml')})
        self.assertEqual(len(problems({'callee.yml': self.reusable(permissions={'contents': 'write'}), 'a.yml': caller})), 1)


class SecretsOfTheCall(unittest.TestCase):
    def documents(self, **call_more: object) -> dict:
        return {'callee.yml': doc('workflow_call', {'j': job()}), 'a.yml': doc('push', {'c': call('callee.yml', **call_more)})}

    def test_a_call_that_reaches_a_self_hosted_job_passes_no_secrets(self) -> None:
        self.assertEqual(problems(self.documents()), [])
        self.assertEqual(problems(self.documents(secrets={})), [])
        self.assertEqual(len(problems(self.documents(secrets={'TOKEN': '${{ secrets.TOKEN }}'}))), 1)

    def test_secrets_inherit_is_a_problem(self) -> None:
        self.assertIn('secrets: inherit', ' '.join(problems(self.documents(secrets='inherit'))))
        self.assertEqual(len(problems(self.documents(secrets='inherit'))), 1)

    def test_a_call_that_cannot_reach_a_self_hosted_job_may_pass_secrets(self) -> None:
        hosted = {'callee.yml': doc('workflow_call', {'j': {'runs-on': 'ubuntu-latest', 'steps': []}}), 'a.yml': doc('push', {'c': call('callee.yml', secrets='inherit')})}
        self.assertEqual(problems(hosted), [])

    def test_the_reach_goes_through_calls(self) -> None:
        documents = {'leaf.yml': doc('workflow_call', {'j': job()}), 'mid.yml': doc('workflow_call', {'m': call('leaf.yml')}), 'top.yml': doc('push', {'t': call('mid.yml', secrets='inherit')})}
        self.assertEqual(len(problems(documents)), 1)


class ThisRepository(unittest.TestCase):
    def test_the_environment_of_a_run_names_it(self) -> None:
        with mock.patch.dict('os.environ', {'GITHUB_REPOSITORY': 'o/n'}):
            self.assertEqual(this_repository(), 'o/n')

    def test_else_the_git_remote_does(self) -> None:
        for url, wanted in (('https://github.com/o/n.git', 'o/n'), ('git@github.com:o/n.git', 'o/n'), ('https://github.com/o/n', 'o/n'), ('https://github.com/o/n/', 'o/n'),
                            ('https://example.com/o/n.git', None), ('', None)):
            result = subprocess.CompletedProcess([], 0, stdout=url + '\n')
            with mock.patch.dict('os.environ', {}, clear=True), mock.patch('subprocess.run', return_value=result):
                self.assertEqual(this_repository(), wanted, url)


if __name__ == '__main__':
    unittest.main()
