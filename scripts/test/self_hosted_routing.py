"""The rules a job must meet to run on the self-hosted runners (docs/ci-runners.md, #2201), judged over all the workflows of the repository.

A job is judged unless its `runs-on` is plainly a GitHub-hosted label: a literal `ubuntu-*`, `windows-*`, `macos-*` or `xcode-*` label (the image of an Xcode), or a matrix whose values are all such
literals. An expression, an input, a variable, any other label and a runner group count as self-hosted. A judged job is allowed only when:
- its workflow runs only on push, merge_group, pull_request or workflow_dispatch; a reusable workflow (workflow_call) qualifies only when every workflow that calls it does;
- it is not one of the release and publish jobs, which stay hosted;
- it has no container, services, or step that uses docker, sudo or apt;
- its token cannot write and asks for no id-token, judged on the job's own permissions and, for a reusable workflow, on those of the call (a reusable job's token is capped
  by the caller's grant, and a reusable workflow without permissions inherits the caller's);
and a call of a reusable workflow that can reach such a job passes no secrets, and never `secrets: inherit`.
"""

from __future__ import annotations

import os
import pathlib
import re
import subprocess

import yaml

ALLOWED_TRIGGERS = frozenset({'push', 'merge_group', 'pull_request', 'workflow_dispatch'})
HOSTED_LABEL = re.compile(r'(ubuntu|windows|macos|xcode)-[a-z0-9._-]+')
MATRIX_REFERENCE = re.compile(r'\$\{\{\s*matrix\.([A-Za-z0-9_-]+)\s*\}\}')
REMOTE_CALL = re.compile(r'([^/@]+/[^/@]+)/\.github/workflows/([^/@]+)@.+')
FORBIDDEN_STEP_WORDS = ('docker', 'sudo', 'apt-get', 'apt ')
READ_LEVELS = frozenset({'read', 'none'})
# Release and publish: hosted whatever the rules above say. Whole workflows, and single jobs of workflows that also hold other jobs.
NEVER_HOSTED_FILES = frozenset({'release-sbom.yml', 'release-resolve-ref.yml', 'release-snapshot.yml'})
NEVER_HOSTED_JOBS = frozenset({
    ('release-android.yml', 'build'), ('release-desktop.yml', 'crate'), ('release-desktop.yml', 'sign-windows'),
    ('android-play-internal.yml', 'verify'), ('repo.yml', 'release-snapshot'),
})
LOCAL_CALL_PREFIX = './.github/workflows/'


def this_repository() -> str | None:
    """`owner/name` of the repository being checked: from the environment of a workflow run, else from the git remote; None when neither says."""
    named = os.environ.get('GITHUB_REPOSITORY')
    if named:
        return named
    url = subprocess.run(['git', 'config', '--get', 'remote.origin.url'], capture_output=True, text=True, check=False).stdout.strip()
    match = re.search(r'github\.com[:/]([^/]+/[^/]+?)(?:\.git)?/?$', url)
    return match.group(1) if match else None


def load_workflows(directory: pathlib.Path) -> dict[str, dict]:
    """The workflow files of a directory by name: GitHub runs `.yml` and `.yaml`."""
    return {path.name: yaml.safe_load(path.read_text()) or {} for path in sorted([*directory.glob('*.yml'), *directory.glob('*.yaml')])}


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


def matrix_values(job: dict, key: str) -> list | None:
    """The values a static matrix gives `key`, or None when they cannot be read from the file."""
    matrix = (job.get('strategy') or {}).get('matrix') if isinstance(job.get('strategy'), dict) else None
    if not isinstance(matrix, dict):
        return None
    values = matrix.get(key, [])
    if not isinstance(values, list):
        return None
    include = matrix.get('include', [])
    if not isinstance(include, list) or not all(isinstance(entry, dict) for entry in include):
        return None
    values = values + [entry[key] for entry in include if key in entry]
    return values or None


def labels_of(job: dict) -> list | None:
    """Every label the `runs-on` of a job can take, or None when that cannot be read from the file."""
    wanted = job['runs-on']
    found: list = []
    for item in wanted if isinstance(wanted, list) else [wanted]:
        reference = MATRIX_REFERENCE.fullmatch(item) if isinstance(item, str) else None
        values = matrix_values(job, reference.group(1)) if reference else [item]
        if values is None:
            return None
        found += values
    return found


def can_run_self_hosted(job: dict) -> bool:
    """Judged unless the label is plainly a GitHub-hosted one (a job that only calls a reusable workflow has no label of its own)."""
    if 'runs-on' not in job:
        return False
    labels = labels_of(job)
    return labels is None or not all(isinstance(label, str) and HOSTED_LABEL.fullmatch(label.lower()) for label in labels)


class Workflows:
    """The workflow documents of a repository by file name, and what calls what."""

    def __init__(self, documents: dict[str, dict], repository: str | None = None) -> None:
        self.documents = documents
        self.repository = repository.lower() if repository else None

    def jobs(self, name: str) -> dict[str, dict]:
        return {job_id: job for job_id, job in (self.documents[name].get('jobs') or {}).items() if isinstance(job, dict)}

    def triggers(self, name: str) -> frozenset[str]:
        document = self.documents[name]
        on = document.get('on', document.get(True, {}))  # YAML 1.1 reads a bare `on:` key as True
        if isinstance(on, str):
            return frozenset({on})
        return frozenset(on) if isinstance(on, (list, dict)) else frozenset()

    def callee_of(self, job: dict) -> str | None:
        """The workflow file of this repository that a call names: `./.github/workflows/X`, and the same file by its full name `owner/repo/.github/workflows/X@ref` when
        owner/repo is this repository. A call of another repository's workflow names no file here (see is_external_call)."""
        uses = str(job.get('uses', ''))
        remote = REMOTE_CALL.fullmatch(uses)
        if remote:
            return remote.group(2) if remote.group(1).lower() == self.repository else None
        return uses[len(LOCAL_CALL_PREFIX):] if uses.startswith(LOCAL_CALL_PREFIX) else None

    def is_external_call(self, job: dict) -> bool:
        """A call of a reusable workflow of another repository (or of one whose repository is not known): its jobs can name any label, so it is judged as reaching a self-hosted runner."""
        remote = REMOTE_CALL.fullmatch(str(job.get('uses', '')))
        return bool(remote) and remote.group(1).lower() != self.repository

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
        return any(can_run_self_hosted(job) or (self.callee_of(job) is not None and self.reaches_self_hosted(self.callee_of(job), visiting + (name,)))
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
        canonical = name.rsplit('.', 1)[0] + '.yml'
        if canonical in NEVER_HOSTED_FILES or (canonical, job_id) in NEVER_HOSTED_JOBS:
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
        external = self.is_external_call(job)
        callee = self.callee_of(job)
        if not external and (callee is None or not self.reaches_self_hosted(callee)):
            return []
        found = []
        secrets = job.get('secrets')
        if secrets == 'inherit':
            found.append('a call that can reach a self-hosted job passes secrets: inherit')
        elif secrets:
            found.append('a call that can reach a self-hosted job passes secrets')
        if external:
            granted = job['permissions'] if 'permissions' in job else self.documents[name].get('permissions')
            problem = token_problem(granted)
            if problem:
                found.append(f'a call of a workflow of another repository, whose jobs can name any label: the grant of the call is not read-only: {problem}')
            if not self.qualifies(name):
                found.append('a call of a workflow of another repository is in a workflow triggered by something other than ' + ', '.join(sorted(ALLOWED_TRIGGERS)))
        return found

    def problems(self) -> list[str]:
        found = []
        for name in sorted(self.documents):
            for job_id, job in self.jobs(name).items():
                found += [f'{name}: {job_id}: {problem}' for problem in self.call_problems(name, job_id, job)]
                if can_run_self_hosted(job):
                    found += [f'{name}: {job_id}: {problem}' for problem in self.job_problems(name, job_id, job)]
        return found
