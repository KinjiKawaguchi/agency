"""A job that runs on the self-hosted runners (docs/ci-runners.md) sits in a workflow and has a shape that is allowed there (#2201)."""

import pathlib
import unittest

import yaml

ROOT = pathlib.Path(__file__).resolve().parents[2]
WORKFLOWS = ROOT / '.github' / 'workflows'

ALLOWED_TRIGGERS = {'push', 'merge_group', 'pull_request'}
SELF_HOSTED_MARKERS = ('freccia', 'LINUX_RUNNER')
FORBIDDEN_STEP_WORDS = ('docker', 'sudo', 'apt-get', 'apt ')
READ_SCOPES = {'read', 'none'}


def triggers_of(document: dict) -> set[str]:
    on = document.get('on', document.get(True, {}))  # YAML 1.1 reads a bare `on:` key as True
    if isinstance(on, str):
        return {on}
    return set(on) if isinstance(on, (list, dict)) else set()


def is_self_hosted(job: dict) -> bool:
    return any(marker in str(job.get('runs-on', '')) for marker in SELF_HOSTED_MARKERS)


def token_problem(permissions: object) -> str | None:
    """Why the permissions of a job's token are not read-only: they are not declared, or something can be written, or an identity token is asked for."""
    if permissions is None:
        return 'it declares no permissions (the token would get the repository default)'
    if permissions == 'read-all':
        return None
    if not isinstance(permissions, dict):
        return f'its permissions are {permissions!r}, not read-all or a list of read scopes'
    if permissions.get('id-token', 'none') != 'none':
        return 'it asks for an id-token'
    written = sorted(scope for scope, level in permissions.items() if level not in READ_SCOPES)
    return f'it can write {", ".join(written)}' if written else None


def problems_of(document: dict) -> list[str]:
    found = []
    triggers = triggers_of(document)
    for name, job in (document.get('jobs') or {}).items():
        if not isinstance(job, dict) or not is_self_hosted(job):
            continue
        if not triggers or not triggers <= ALLOWED_TRIGGERS:
            found.append(f'{name}: a self-hosted job in a workflow whose triggers are not only {", ".join(sorted(ALLOWED_TRIGGERS))}')
        problem = token_problem(job['permissions'] if 'permissions' in job else document.get('permissions'))
        if problem:
            found.append(f'{name}: a self-hosted job whose token is not read-only: {problem}')
        for key in ('container', 'services'):
            if key in job:
                found.append(f'{name}: a self-hosted job with {key}')
        for step in job.get('steps') or []:
            text = str(step.get('run', '')) + str(step.get('uses', ''))
            found += [f'{name}: a self-hosted job whose step uses {word.strip()}' for word in FORBIDDEN_STEP_WORDS if word in text]
    return found


class SelfHostedJobsOfTheWorkflows(unittest.TestCase):
    def test_no_workflow_has_a_self_hosted_job_that_is_not_allowed_there(self) -> None:
        found = []
        for path in sorted(WORKFLOWS.glob('*.yml')):
            found += [f'{path.name}: {problem}' for problem in problems_of(yaml.safe_load(path.read_text()) or {})]
        self.assertEqual(found, [])


JOB = {'runs-on': '${{ vars.LINUX_RUNNER }}', 'permissions': {'contents': 'read'}, 'steps': [{'run': 'echo hi'}]}


def workflow(on: object, job: dict = JOB) -> dict:
    return {'on': on, 'jobs': {'a': job}}


class TheCheckSeesWhatItIsMeantToSee(unittest.TestCase):
    def test_the_three_triggers_are_allowed_alone_and_together(self) -> None:
        for on in ({'push': None}, {'merge_group': None}, {'pull_request': None}, 'push', ['push', 'pull_request'],
                   {'push': None, 'merge_group': None, 'pull_request': None}):
            self.assertEqual(problems_of(workflow(on)), [], on)

    def test_any_other_trigger_is_a_problem_alone_or_among_the_allowed(self) -> None:
        for on in ({'schedule': None}, {'workflow_dispatch': None}, {'release': None}, 'workflow_call', ['push', 'schedule'],
                   {'push': None, 'release': None}):
            self.assertEqual(len(problems_of(workflow(on))), 1, on)

    def test_no_trigger_at_all_is_a_problem(self) -> None:
        self.assertEqual(len(problems_of({'jobs': {'a': JOB}})), 1)

    def test_a_container_or_services_is_a_problem(self) -> None:
        self.assertEqual(len(problems_of(workflow('push', {**JOB, 'container': 'x'}))), 1)
        self.assertEqual(len(problems_of(workflow('push', {**JOB, 'services': {}}))), 1)

    def test_a_step_with_docker_sudo_or_apt_is_a_problem(self) -> None:
        for step in ('docker run x', 'sudo make', 'apt-get install y', 'apt update'):
            self.assertEqual(len(problems_of(workflow('push', {**JOB, 'steps': [{'run': step}]}))), 1, step)
        self.assertEqual(len(problems_of(workflow('push', {**JOB, 'steps': [{'uses': 'docker/build-push-action@v6'}]}))), 1)

    def test_the_token_must_be_declared_and_read_only(self) -> None:
        bare = {key: value for key, value in JOB.items() if key != 'permissions'}
        self.assertEqual(len(problems_of(workflow('push', bare))), 1)                                    # not declared
        self.assertEqual(problems_of({**workflow('push', bare), 'permissions': {'contents': 'read'}}), [])  # declared for the workflow
        self.assertEqual(len(problems_of({**workflow('push', bare), 'permissions': {'contents': 'write'}})), 1)
        for permissions in ('read-all', {}, {'contents': 'read', 'actions': 'none'}, {'id-token': 'none'}):
            self.assertEqual(problems_of(workflow('push', {**JOB, 'permissions': permissions})), [], permissions)
        for permissions in ('write-all', {'contents': 'write'}, {'pull-requests': 'write'}, {'actions': 'write'}, {'contents': 'read', 'checks': 'write'},
                            {'id-token': 'write'}, {'id-token': 'read'}, {'contents': 'maybe'}, ['contents'], 5):
            self.assertEqual(len(problems_of(workflow('push', {**JOB, 'permissions': permissions}))), 1, permissions)

    def test_the_job_declaration_wins_over_the_workflow_one(self) -> None:
        wide = {**workflow('push'), 'permissions': {'contents': 'write'}}
        self.assertEqual(problems_of(wide), [])                                                          # the job's own read-only list is the one in force
        bare = {key: value for key, value in JOB.items() if key != 'permissions'}
        self.assertEqual(len(problems_of({**workflow('push', {**bare, 'permissions': {'contents': 'write'}}), 'permissions': {'contents': 'read'}})), 1)

    def test_a_literal_label_is_found_too(self) -> None:
        job = {'runs-on': ['self-hosted', 'freccia-linux'], 'permissions': {}, 'steps': []}
        self.assertEqual(len(problems_of(workflow('schedule', job))), 1)

    def test_a_job_on_a_hosted_runner_is_left_alone(self) -> None:
        job = {'runs-on': 'ubuntu-latest', 'container': 'x', 'steps': [{'run': 'sudo docker run x'}]}
        self.assertEqual(problems_of(workflow('schedule', job)), [])


if __name__ == '__main__':
    unittest.main()
