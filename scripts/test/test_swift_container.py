"""The Linux Swift jobs take their image from ECR Public and, when it refuses, the same digest from Docker Hub (agency#5401)."""

from __future__ import annotations

import json
import os
import re
import subprocess
import tempfile
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
SCRIPT = ROOT / 'apple' / 'scripts' / 'swift-container.sh'
JOBS = (('apple.yml', 'apple-package'), ('apple-optimized.yml', 'optimized'))
DIGEST = 'sha256:' + 'a' * 64
IMAGE = f'public.ecr.aws/docker/library/swift:6.4@{DIGEST}'
FIRST = f'public.ecr.aws/docker/library/swift@{DIGEST}'
SECOND = f'docker.io/library/swift@{DIGEST}'


def job(workflow: str, name: str) -> dict:
    return yaml.safe_load((ROOT / '.github' / 'workflows' / workflow).read_text())['jobs'][name]


class Runner:
    """A folder with a `docker` that records each call and refuses to pull from the registries named, and a `sleep` that does not wait."""

    def __init__(self, folder: Path, refusing: tuple[str, ...] = (), step_status: int = 0) -> None:
        self.folder = folder
        self.calls = folder / 'calls'
        refused = '|'.join(f'{name}@*' for name in refusing) or 'none'
        self.stub('docker', f'printf "%s\\n" "$*" >> "{self.calls}"\nif [ "$1" = pull ]; then case "$3" in {refused}) exit 1 ;; esac; fi\n'
                            f'if [ "$1" = exec ]; then exit {step_status}; fi\n')
        self.stub('sleep', '')
        (folder / 'path').write_text('')

    def stub(self, name: str, body: str) -> None:
        path = self.folder / name
        path.write_text(f'#!/usr/bin/env bash\n{body}')
        path.chmod(0o755)

    def script(self, *arguments: str, **environment: str) -> subprocess.CompletedProcess:
        env = {'PATH': f'{self.folder}:{os.environ["PATH"]}', 'SWIFT_IMAGE': IMAGE, 'GITHUB_WORKSPACE': '/w', 'RUNNER_TEMP': str(self.folder),
               'GITHUB_PATH': str(self.folder / 'path'), **environment}
        return subprocess.run(['bash', str(SCRIPT), *arguments], env=env, cwd=self.folder, capture_output=True, text=True)

    def made(self, verb: str) -> list[str]:
        return [line for line in self.calls.read_text().splitlines() if line.split()[0] == verb]


class Pulling(unittest.TestCase):
    def setUp(self) -> None:
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = Path(folder.name)

    def test_the_first_registry_that_gives_the_image_is_the_only_one_asked(self) -> None:
        runner = Runner(self.folder)
        self.assertEqual(runner.script('start').returncode, 0)
        self.assertEqual(runner.made('pull'), [f'pull --quiet {FIRST}'])
        self.assertIn(f'{FIRST} tail -f /dev/null', runner.made('run')[0])

    def test_after_three_refusals_the_same_digest_is_taken_from_docker_hub(self) -> None:
        runner = Runner(self.folder, refusing=('public.ecr.aws/docker/library/swift',))
        self.assertEqual(runner.script('start').returncode, 0)
        self.assertEqual(runner.made('pull'), [f'pull --quiet {FIRST}'] * 3 + [f'pull --quiet {SECOND}'])
        self.assertIn(f'{SECOND} tail -f /dev/null', runner.made('run')[0])

    def test_when_both_refuse_the_job_fails_and_blames_the_registry(self) -> None:
        runner = Runner(self.folder, refusing=('public.ecr.aws/docker/library/swift', 'docker.io/library/swift'))
        result = runner.script('start')
        self.assertEqual(result.returncode, 1)
        self.assertIn('::error::registry refused', result.stdout)
        self.assertEqual(len(runner.made('pull')), 6)
        self.assertEqual(runner.made('run'), [])

    def test_the_shell_it_puts_on_the_path_is_this_script_in_the_workspace(self) -> None:
        runner = Runner(self.folder)
        runner.script('start')
        shims = Path((self.folder / 'path').read_text().strip())
        self.assertIn('exec bash "/w/apple/scripts/swift-container.sh" run "$1"', (shims / 'swift-shell').read_text())
        self.assertTrue(os.access(shims / 'swift-shell', os.X_OK))


class RunningAStep(unittest.TestCase):
    def test_a_step_runs_where_it_is_with_what_github_and_the_jobs_set_and_nothing_else_of_the_runner(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            runner = Runner(Path(folder))
            self.assertEqual(runner.script('run', '/t/step.sh', BUILD_STATE='x', AGENCY_FUZZ_CASES='40', JAVA_HOME='/jdk').returncode, 0)
            call = runner.made('exec')[0]
            for name in ('BUILD_STATE', 'AGENCY_FUZZ_CASES', 'GITHUB_WORKSPACE', 'RUNNER_TEMP'):
                self.assertIn(f'--env {name}', call)
            self.assertNotIn('JAVA_HOME', call)
            self.assertNotIn('--env PATH', call)
            self.assertTrue(call.endswith(f'--workdir {os.path.realpath(folder)} swift-ci bash -e -o pipefail /t/step.sh'), call)

    def test_a_step_that_fails_in_the_container_fails_with_its_status(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            runner = Runner(Path(folder), step_status=7)
            self.assertEqual(runner.script('run', '/t/step.sh').returncode, 7)

    def test_a_token_never_reaches_the_container(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            runner = Runner(Path(folder))
            runner.script('run', '/t/step.sh', GITHUB_TOKEN='x', AGENCY_UPLOAD_TOKEN='y', ACTIONS_RUNTIME_TOKEN='z')
            self.assertNotIn('TOKEN', runner.made('exec')[0])


class TheJobs(unittest.TestCase):
    def test_both_start_the_container_before_the_first_step_that_needs_it(self) -> None:
        for workflow, name in JOBS:
            with self.subTest(workflow):
                found = job(workflow, name)
                self.assertNotIn('container', found)
                self.assertEqual(found['defaults']['run']['shell'], 'swift-shell {0}')
                runs = [step for step in found['steps'] if 'run' in step]
                self.assertEqual((runs[0]['run'], runs[0]['shell']), ('bash apple/scripts/swift-container.sh start', 'bash'))

    def test_what_a_step_sets_in_its_environment_reaches_the_container(self) -> None:
        passed = re.search(r'^\s+(CI \|.*)\) passed', SCRIPT.read_text(), re.M).group(1).split(' | ')  # type: ignore[union-attr]
        for workflow, name in JOBS:
            for step in job(workflow, name)['steps']:
                for key in step.get('env', {}):
                    with self.subTest(f'{workflow}: {key}'):
                        self.assertTrue(key in passed or any(pattern.endswith('*') and key.startswith(pattern[:-1]) for pattern in passed))

    def test_renovate_reads_the_image_of_both_so_that_one_update_moves_both(self) -> None:
        managers = json.loads((ROOT / 'renovate.json').read_text())['customManagers']
        manager = next(manager for manager in managers if manager.get('datasourceTemplate') == 'docker')
        pattern = re.sub(r'\(\?<(\w+)>', r'(?P<\1>', manager['matchStrings'][0])
        files = re.compile(manager['managerFilePatterns'][0].strip('/'))
        images = set()
        for workflow, name in JOBS:
            with self.subTest(workflow):
                self.assertRegex(f'.github/workflows/{workflow}', files)
                found = re.search(pattern, (ROOT / '.github' / 'workflows' / workflow).read_text())
                assert found is not None, 'Renovate finds no image in the workflow'
                self.assertEqual(f"{found['depName']}:{found['currentValue']}@{found['currentDigest']}", job(workflow, name)['env']['SWIFT_IMAGE'])
                images.add(job(workflow, name)['env']['SWIFT_IMAGE'])
        self.assertEqual(len(images), 1)


if __name__ == '__main__':
    unittest.main()
