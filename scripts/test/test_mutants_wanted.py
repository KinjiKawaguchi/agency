"""A mutation job whose pull request was closed or merged while it waited, or whose head has moved on, ends in seconds (the `wanted` step of mutation-rust.yml and mutation-web.yml).

The three runners of the label `agency-mutants` serve the shards of every pull request. A shard that starts for a pull request that is gone judges lines nobody reads and
holds a runner for up to 38 minutes while the shards of the open ones wait, so the first step asks the API and the steps after it read its answer.
"""
from __future__ import annotations

import os
import socket
import stat
import subprocess
import tempfile
import unittest
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[2]
WORKFLOWS = ROOT / '.github' / 'workflows'
# The jobs that run on the runners of the mutation jobs and do the work of a mutation run.
JOBS = (('mutation-rust.yml', 'mutation-rust'), ('mutation-rust.yml', 'client-protocol'), ('mutation-web.yml', 'mutation-web'))
HEAD = 'a' * 40
MOVED = 'b' * 40


def steps_of(file: str, job: str) -> list[dict]:
    return yaml.safe_load((WORKFLOWS / file).read_text())['jobs'][job]['steps']


def wanted_step(file: str, job: str) -> dict:
    return next(step for step in steps_of(file, job) if step.get('id') == 'wanted')


class TheStepIsFirstAndTheOthersReadIt(unittest.TestCase):
    def test_it_is_the_first_step_of_every_job_that_runs_on_the_mutation_runners(self) -> None:
        for file, job in JOBS:
            with self.subTest(job=job):
                self.assertEqual(steps_of(file, job)[0].get('id'), 'wanted', 'before the checkout, which is the first minutes of a shard')

    def test_every_step_after_it_runs_only_when_it_said_go(self) -> None:
        for file, job in JOBS:
            for step in steps_of(file, job)[1:]:
                with self.subTest(job=job, step=step.get('name') or step.get('uses')):
                    self.assertIn("steps.wanted.outputs.go == 'true'", step.get('if', ''))

    def test_the_three_steps_are_the_same_step(self) -> None:
        first = wanted_step(*JOBS[0])
        for file, job in JOBS[1:]:
            with self.subTest(job=job):
                self.assertEqual(wanted_step(file, job), first)

    def test_the_step_reads_a_pull_request_with_the_token_of_the_run_and_needs_no_write(self) -> None:
        step = wanted_step(*JOBS[0])
        self.assertEqual(step['env']['PULL'], '${{ github.event.pull_request.number }}')
        self.assertEqual(step['env']['HEAD_SHA'], '${{ github.event.pull_request.head.sha }}')
        self.assertEqual(step['env']['GH_TOKEN'], '${{ github.token }}')
        for file, _ in JOBS:
            self.assertEqual(yaml.safe_load((WORKFLOWS / file).read_text())['permissions'], {'contents': 'read'})


def run_step(answer: str | None, pull: str = '7', exit_code: int = 0) -> tuple[str, str]:
    """The step's `go` and its summary, with a `curl` that answers `answer` (None: it fails)."""
    script = wanted_step(*JOBS[0])['run']
    with tempfile.TemporaryDirectory() as folder:
        folder_path = Path(folder)
        bin_dir = folder_path / 'bin'
        bin_dir.mkdir()
        fake = bin_dir / 'curl'
        fake.write_text('#!/bin/sh\n' + ('exit 22\n' if answer is None else f"printf '%s' '{answer}'\nexit {exit_code}\n"))
        fake.chmod(fake.stat().st_mode | stat.S_IXUSR)
        output, summary = folder_path / 'output', folder_path / 'summary'
        env = {'PATH': f'{bin_dir}:{os.environ["PATH"]}', 'GITHUB_OUTPUT': str(output), 'GITHUB_STEP_SUMMARY': str(summary), 'GH_TOKEN': 'token', 'REPO': 'acme/app', 'PULL': pull, 'HEAD_SHA': HEAD}
        # No standard input: bash reads the user's ~/.bashrc, which puts /bin before the fake curl in PATH, when its standard input is a socket (it takes it for a remote shell),
        # and the suite can leave a socket there for a test that runs later.
        # With no standard input: bash reads ~/.bashrc when its input is a socket (it takes it for a remote shell), and that puts /bin before the fake curl in PATH.
        subprocess.run(['bash', '-e', '-c', script], env=env, check=True, capture_output=True, text=True, stdin=subprocess.DEVNULL)
        return output.read_text().strip(), summary.read_text() if summary.exists() else ''


def pull(state: str, sha: str) -> str:
    return f'{{"state": "{state}", "head": {{"sha": "{sha}"}}}}'


class TheDecision(unittest.TestCase):
    def test_an_open_pull_request_at_the_head_of_the_run_goes_on(self) -> None:
        self.assertEqual(run_step(pull('open', HEAD)), ('go=true', ''))

    def test_a_closed_or_merged_pull_request_ends_the_job(self) -> None:
        output, summary = run_step(pull('closed', HEAD))
        self.assertEqual(output, 'go=false')
        for text in (HEAD[:9], '#7', 'closed', 'nothing to judge'):
            self.assertIn(text, summary)

    def test_a_pull_request_whose_head_moved_ends_the_job(self) -> None:
        output, summary = run_step(pull('open', MOVED))
        self.assertEqual(output, 'go=false')
        self.assertIn(MOVED[:9], summary)

    def test_an_answer_that_cannot_be_read_runs_the_job(self) -> None:
        for answer in (None, '', '{"message": "API rate limit exceeded"}', 'not json'):
            with self.subTest(answer=answer):
                self.assertEqual(run_step(answer), ('go=true', ''))

    def test_the_decision_is_the_same_when_the_standard_input_of_the_suite_is_a_socket(self) -> None:
        # bash takes a shell whose standard input is a socket for a remote shell and reads ~/.bashrc, which can put another curl before the fake one in PATH.
        mine, other = socket.socketpair()
        saved = os.dup(0)
        self.addCleanup(mine.close)
        self.addCleanup(other.close)
        self.addCleanup(os.close, saved)
        self.addCleanup(os.dup2, saved, 0)
        os.dup2(mine.fileno(), 0)
        self.assertEqual(run_step(pull('closed', HEAD))[0], 'go=false')

    def test_a_run_with_no_pull_request_asks_nothing_and_goes_on(self) -> None:
        self.assertEqual(run_step(pull('closed', MOVED), pull=''), ('go=true', ''), 'a run by hand has no pull request to ask about')


if __name__ == '__main__':
    unittest.main()
