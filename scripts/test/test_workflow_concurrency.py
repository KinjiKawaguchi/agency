"""A new push to a pull request cancels the runs it supersedes, and nothing else is cancelled.

Runner time is shared, so a pull request's older runs must not go on after its head moved. But a run for a commit of main (a push) or for a merge group
is a verdict on that commit, and a later one must not cancel it, nor push it out of the queue: GitHub keeps one running and one waiting run
per group, and a newer waiting run replaces the older one, so those runs get a group of their own (the commit).

The test reads each workflow's `concurrency` and evaluates its group and `cancel-in-progress` for the events that workflow listens to.
"""

from __future__ import annotations

import re
import unittest
from pathlib import Path

import yaml

WORKFLOWS = Path(__file__).resolve().parents[2] / '.github' / 'workflows'

# Workflows whose runs on push are not verdicts on a commit: release-please acts on the newest main, and the one waiting run is the newest.
ACTS_ON_THE_NEWEST_PUSH = {'release-please.yml'}

QUOTED = re.compile(r"('(?:[^']*)')")
NAME = re.compile(r'[A-Za-z_][A-Za-z0-9_.]*')


def evaluate(expression: str, context: dict[str, str]) -> object:
    """The `${{ }}` expressions of a concurrency block: names of the context, strings, `==`, `!=`, `&&`, `||`, as GitHub reads them (a missing name is '')."""
    pieces = QUOTED.split(expression)
    python = ''
    for index, piece in enumerate(pieces):
        if index % 2:
            python += piece
            continue
        piece = piece.replace('&&', ' and ').replace('||', ' or ')
        python += NAME.sub(lambda found: found.group() if found.group() in ('and', 'or', 'not', 'True', 'False') else f'ctx.get({found.group()!r}, "")', piece)
    return eval(python, {'__builtins__': {}}, {'ctx': context})  # noqa: S307 - the workflows of this repository, in a test


def render(template: object, context: dict[str, str]) -> object:
    """A value of the workflow: a literal, or text with expressions in it."""
    if not isinstance(template, str) or '${{' not in template:
        return template
    whole = re.fullmatch(r'\$\{\{(.*)\}\}', template.strip())
    if whole:
        return evaluate(whole.group(1), context)
    return re.sub(r'\$\{\{(.*?)\}\}', lambda found: str(evaluate(found.group(1), context)), template)


def load(name: str) -> dict:
    return yaml.safe_load((WORKFLOWS / name).read_text())


def triggers(document: dict) -> set[str]:
    on = document.get('on', document.get(True))
    return {on} if isinstance(on, str) else set(on)


def event(name: str, number: str = '', sha: str = 'a', inputs_tag: str = '') -> dict[str, str]:
    """What a workflow sees when `name` starts it: a pull request has its number and a merge ref; the rest have the branch and a commit."""
    context = {'github.event_name': name, 'github.workflow': 'w', 'github.sha': sha, 'inputs.tag': inputs_tag}
    if name == 'pull_request':
        context.update({'github.event.pull_request.number': number, 'github.ref': f'refs/pull/{number}/merge'})
    elif name == 'merge_group':
        context['github.ref'] = f'refs/heads/gh-readonly-queue/main/pr-1-{sha}'
    else:
        context['github.ref'] = 'refs/heads/main'
    return context


def group_and_cancel(document: dict, context: dict[str, str]) -> tuple[object, bool]:
    block = document['concurrency']
    return render(block['group'], context), bool(render(block.get('cancel-in-progress', False), context))


class OldRunsOfAPullRequestAreCancelled(unittest.TestCase):
    def test_every_workflow_that_a_pull_request_starts_cancels_its_older_run_of_the_same_pull_request(self) -> None:
        for path in sorted(WORKFLOWS.glob('*.yml')):
            document = load(path.name)
            if 'pull_request' not in triggers(document):
                continue
            with self.subTest(path.name):
                self.assertIn('concurrency', document, 'no concurrency: a new push leaves the older run going')
                first, cancels = group_and_cancel(document, event('pull_request', '7', sha='a'))
                again, _ = group_and_cancel(document, event('pull_request', '7', sha='b'))
                other, _ = group_and_cancel(document, event('pull_request', '8', sha='a'))
                self.assertTrue(cancels, 'a new push does not cancel the run of the pull request')
                self.assertEqual(first, again, 'a new commit of one pull request is in another group: the older run is not found')
                self.assertNotEqual(first, other, 'two pull requests share a group: one cancels the other')


class OtherRunsAreNeverCancelled(unittest.TestCase):
    def test_a_push_or_a_merge_group_is_not_cancelled_and_has_its_own_group(self) -> None:
        for path in sorted(WORKFLOWS.glob('*.yml')):
            document = load(path.name)
            if path.name in ACTS_ON_THE_NEWEST_PUSH or 'concurrency' not in document:
                continue
            for name in sorted(triggers(document) & {'push', 'merge_group'}):
                with self.subTest(f'{path.name} on {name}'):
                    first, cancels = group_and_cancel(document, event(name, sha='a'))
                    second, _ = group_and_cancel(document, event(name, sha='b'))
                    self.assertFalse(cancels, 'a later run cancels the verdict on an earlier commit')
                    self.assertNotEqual(first, second, 'two commits share a group: a waiting run is replaced by the newer one')

    def test_a_workflow_started_by_a_pull_request_and_by_a_push_is_not_left_without_concurrency(self) -> None:
        for path in sorted(WORKFLOWS.glob('*.yml')):
            document = load(path.name)
            if {'pull_request', 'push'} <= triggers(document):
                with self.subTest(path.name):
                    self.assertIn('concurrency', document)


class TheEvaluator(unittest.TestCase):
    def test_it_reads_what_the_workflows_write(self) -> None:
        context = event('pull_request', '7')
        self.assertEqual(render('ci-${{ github.ref }}', context), 'ci-refs/pull/7/merge')
        self.assertIs(render("${{ github.event_name == 'pull_request' }}", context), True)
        self.assertIs(render("${{ github.event_name == 'pull_request' }}", event('push')), False)
        self.assertIs(render("${{ github.event_name != 'merge_group' }}", event('merge_group')), False)
        self.assertEqual(render("${{ github.event_name == 'pull_request' && github.ref || github.sha }}", event('push', sha='c')), 'c')
        self.assertEqual(render("${{ github.event_name == 'pull_request' && github.ref || github.sha }}", context), 'refs/pull/7/merge')
        self.assertEqual(render('${{ github.event.pull_request.number || github.ref }}', event('push')), 'refs/heads/main')
        self.assertIs(render("${{ inputs.tag == '' }}", event('pull_request', '1')), True)
        self.assertIs(render("${{ inputs.tag == '' }}", event('workflow_dispatch', inputs_tag='v1')), False)
        self.assertIs(render(True, context), True)


if __name__ == '__main__':
    unittest.main()
