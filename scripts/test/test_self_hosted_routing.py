"""The rules for jobs on the self-hosted runners (self_hosted_routing.py) hold for the workflows of the repository, and the rules see what they are meant to see (#2201)."""

import pathlib
import unittest

import yaml

from self_hosted_routing import Workflows

WORKFLOW_DIR = pathlib.Path(__file__).resolve().parents[2] / '.github' / 'workflows'
READ = {'contents': 'read'}
RUNNER = '${{ vars.LINUX_RUNNER }}'


def job(**more: object) -> dict:
    return {'runs-on': RUNNER, 'steps': [{'run': 'echo hi'}], **more}


def doc(on: object, jobs: dict, **more: object) -> dict:
    return {'on': on, 'permissions': READ, 'jobs': jobs, **more}


def call(workflow: str, **more: object) -> dict:
    return {'uses': f'./.github/workflows/{workflow}', **more}


def problems(documents: dict) -> list[str]:
    return Workflows(documents).problems()


def one(on: object, a_job: dict | None = None, **more: object) -> list[str]:
    return problems({'w.yml': doc(on, {'j': a_job or job()}, **more)})


class TheWorkflowsOfTheRepository(unittest.TestCase):
    def test_no_job_that_can_run_self_hosted_breaks_a_rule(self) -> None:
        documents = {path.name: yaml.safe_load(path.read_text()) or {} for path in sorted(WORKFLOW_DIR.glob('*.yml'))}
        self.assertEqual(problems(documents), [])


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


class Steps(unittest.TestCase):
    def test_a_container_or_services_is_a_problem(self) -> None:
        self.assertEqual(len(one('push', job(container='x'))), 1)
        self.assertEqual(len(one('push', job(services={}))), 1)

    def test_a_step_with_docker_sudo_or_apt_is_a_problem(self) -> None:
        for step in ('docker run x', 'sudo make', 'apt-get install y', 'apt update'):
            self.assertEqual(len(one('push', job(steps=[{'run': step}]))), 1, step)
        self.assertEqual(len(one('push', job(steps=[{'uses': 'docker/build-push-action@v6'}]))), 1)

    def test_a_literal_label_is_found_and_a_hosted_job_is_left_alone(self) -> None:
        self.assertEqual(len(one('schedule', job(**{'runs-on': ['self-hosted', 'freccia-linux']}))), 1)
        hosted = {'runs-on': 'ubuntu-latest', 'container': 'x', 'steps': [{'run': 'sudo docker run x'}], 'permissions': {'contents': 'write'}}
        self.assertEqual(one('schedule', hosted), [])


class ReleaseJobs(unittest.TestCase):
    def test_the_release_and_publish_jobs_stay_hosted(self) -> None:
        for name, job_id in (('android-release.yml', 'build'), ('desktop-release.yml', 'crate'), ('desktop-release.yml', 'sign-windows'),
                             ('android-play-internal.yml', 'verify'), ('repo.yml', 'release-snapshot'), ('sbom.yml', 'sbom'), ('resolve-ref.yml', 'any'),
                             ('release-snapshot.yml', 'any')):
            self.assertEqual(len(problems({name: doc('push', {job_id: job()})})), 1, (name, job_id))

    def test_other_jobs_of_those_workflows_and_the_same_job_id_elsewhere_are_not_named(self) -> None:
        self.assertEqual(problems({'android-release.yml': doc('push', {'other': job()})}), [])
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


if __name__ == '__main__':
    unittest.main()
