"""The rules a job must meet to run on the self-hosted runners (docs/ci-runners.md, #2201), judged over all the workflows of the repository.

A job that can run there (its `runs-on` names the label or the variable that picks it) is allowed only when:
- its workflow runs only on push, merge_group, pull_request or workflow_dispatch; a reusable workflow (workflow_call) qualifies only when every workflow that calls it does;
- it is not one of the release and publish jobs, which stay hosted;
- it has no container, services, or step that uses docker, sudo or apt;
- its token cannot write and asks for no id-token, judged on the job's own permissions and, for a reusable workflow, on those of the call (a reusable job's token is capped
  by the caller's grant, and a reusable workflow without permissions inherits the caller's);
and a call of a reusable workflow that can reach such a job passes no secrets, and never `secrets: inherit`.
"""

from __future__ import annotations

ALLOWED_TRIGGERS = frozenset({'push', 'merge_group', 'pull_request', 'workflow_dispatch'})
SELF_HOSTED_MARKERS = ('freccia', 'LINUX_RUNNER')
FORBIDDEN_STEP_WORDS = ('docker', 'sudo', 'apt-get', 'apt ')
READ_LEVELS = frozenset({'read', 'none'})
# Release and publish: hosted whatever the rules above say. Whole workflows, and single jobs of workflows that also hold other jobs.
NEVER_HOSTED_FILES = frozenset({'sbom.yml', 'resolve-ref.yml', 'release-snapshot.yml'})
NEVER_HOSTED_JOBS = frozenset({
    ('android-release.yml', 'build'), ('desktop-release.yml', 'crate'), ('desktop-release.yml', 'sign-windows'),
    ('android-play-internal.yml', 'verify'), ('repo.yml', 'release-snapshot'),
})
LOCAL_CALL_PREFIX = './.github/workflows/'


def token_problem(permissions: object) -> str | None:
    """Why a `permissions` value is not read-only: not declared, something can be written, or an identity token is asked for."""
    if permissions is None:
        return 'it declares no permissions (the token would get the repository default)'
    if permissions == 'read-all':
        return None
    if not isinstance(permissions, dict):
        return f'its permissions are {permissions!r}, not read-all or a list of read scopes'
    if permissions.get('id-token', 'none') != 'none':
        return 'it asks for an id-token'
    written = sorted(scope for scope, level in permissions.items() if level not in READ_LEVELS)
    return f'it can write {", ".join(written)}' if written else None


def is_self_hosted(job: dict) -> bool:
    return any(marker in str(job.get('runs-on', '')) for marker in SELF_HOSTED_MARKERS)


class Workflows:
    """The workflow documents of a repository by file name, and what calls what."""

    def __init__(self, documents: dict[str, dict]) -> None:
        self.documents = documents

    def jobs(self, name: str) -> dict[str, dict]:
        return {job_id: job for job_id, job in (self.documents[name].get('jobs') or {}).items() if isinstance(job, dict)}

    def triggers(self, name: str) -> frozenset[str]:
        document = self.documents[name]
        on = document.get('on', document.get(True, {}))  # YAML 1.1 reads a bare `on:` key as True
        if isinstance(on, str):
            return frozenset({on})
        return frozenset(on) if isinstance(on, (list, dict)) else frozenset()

    def callee_of(self, job: dict) -> str | None:
        uses = str(job.get('uses', ''))
        return uses[len(LOCAL_CALL_PREFIX):] if uses.startswith(LOCAL_CALL_PREFIX) else None

    def callers(self, name: str) -> list[tuple[str, str, dict]]:
        """Every call of the workflow `name`: (calling workflow, job id of the call, the job)."""
        return [(caller, job_id, job) for caller in self.documents for job_id, job in self.jobs(caller).items() if self.callee_of(job) == name]

    def qualifies(self, name: str, visiting: tuple[str, ...] = ()) -> bool:
        """The workflow runs only on allowed events; a reusable one only when it is called, and only by workflows that qualify."""
        triggers = self.triggers(name)
        if name in visiting or not triggers or not triggers <= ALLOWED_TRIGGERS | {'workflow_call'}:
            return False
        if 'workflow_call' not in triggers:
            return True
        callers = self.callers(name)
        return bool(callers) and all(self.qualifies(caller, visiting + (name,)) for caller, _, _ in callers)

    def reaches_self_hosted(self, name: str, visiting: tuple[str, ...] = ()) -> bool:
        if name in visiting or name not in self.documents:
            return False
        return any(is_self_hosted(job) or (self.callee_of(job) is not None and self.reaches_self_hosted(self.callee_of(job), visiting + (name,)))
                   for job in self.jobs(name).values())

    def grant_problems(self, name: str, visiting: tuple[str, ...] = ()) -> list[str]:
        """For a reusable workflow that declares no permissions of its own: what the calls give its jobs, up through the callers."""
        found = []
        for caller, job_id, call in self.callers(name):
            granted = call['permissions'] if 'permissions' in call else self.documents[caller].get('permissions')
            if granted is not None:
                problem = token_problem(granted)
            elif 'workflow_call' in self.triggers(caller) and caller not in visiting:
                found += self.grant_problems(caller, visiting + (name,))
                continue
            else:
                problem = token_problem(None)
            if problem:
                found.append(f'the call from {caller} ({job_id}): {problem}')
        return found

    def token_problems(self, name: str, job: dict) -> list[str]:
        declared = job['permissions'] if 'permissions' in job else self.documents[name].get('permissions')
        if declared is not None:
            problem = token_problem(declared)
            return [problem] if problem else []
        if 'workflow_call' in self.triggers(name):
            return self.grant_problems(name)
        return [token_problem(None) or '']

    def job_problems(self, name: str, job_id: str, job: dict) -> list[str]:
        found = []
        if name in NEVER_HOSTED_FILES or (name, job_id) in NEVER_HOSTED_JOBS:
            found.append('a release or publish job stays on a hosted runner')
        if not self.qualifies(name):
            found.append(f'its workflow (or a workflow that calls it) is triggered by something other than {", ".join(sorted(ALLOWED_TRIGGERS))}')
        found += [f'a self-hosted job with {key}' for key in ('container', 'services') if key in job]
        for step in job.get('steps') or []:
            text = str(step.get('run', '')) + str(step.get('uses', ''))
            found += [f'a self-hosted job whose step uses {word.strip()}' for word in FORBIDDEN_STEP_WORDS if word in text]
        found += [f'a self-hosted job whose token is not read-only: {problem}' for problem in self.token_problems(name, job)]
        return found

    def call_problems(self, name: str, job_id: str, job: dict) -> list[str]:
        callee = self.callee_of(job)
        if callee is None or not self.reaches_self_hosted(callee) or 'secrets' not in job:
            return []
        secrets = job['secrets']
        if secrets == 'inherit':
            return ['a call that can reach a self-hosted job passes secrets: inherit']
        return ['a call that can reach a self-hosted job passes secrets'] if secrets else []

    def problems(self) -> list[str]:
        found = []
        for name in sorted(self.documents):
            for job_id, job in self.jobs(name).items():
                found += [f'{name}: {job_id}: {problem}' for problem in self.call_problems(name, job_id, job)]
                if is_self_hosted(job):
                    found += [f'{name}: {job_id}: {problem}' for problem in self.job_problems(name, job_id, job)]
        return found
