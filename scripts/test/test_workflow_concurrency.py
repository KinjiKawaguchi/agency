"""A new push to a pull request cancels the runs it supersedes, and nothing else is cancelled.

Runner time is shared, so a pull request's older runs must not go on after its head moved. But a run for a commit of main (a push) or for a merge group
is a verdict on that commit, and a later one must not cancel it, nor push it out of the queue: GitHub keeps one running and one waiting run
per group, and a newer waiting run replaces the older one, so those runs get a group of their own (the commit). A run by hand is not cancelled,
but two of them on one commit share that group, and the newer replaces the one that waits.

The test reads each workflow's `concurrency` and evaluates its group and `cancel-in-progress` for the events that workflow listens to. The
workflows that a push or a merge group starts call others (`uses: ./.github/workflows/...`), and a called workflow's own `concurrency` counts for those
runs too, so the callees, and theirs, are held to the same rule as the workflow that calls them.
"""

from __future__ import annotations

import json
import re
import unittest
from pathlib import Path

import yaml

WORKFLOWS = Path(__file__).resolve().parents[2] / '.github' / 'workflows'

# Workflows whose runs on push are not verdicts on a commit: release-please acts on the newest main, and the one waiting run is the newest. It calls the
# release workflows with a tag, whose groups are the tag's, so they are left out with it.
ACTS_ON_THE_NEWEST_PUSH = {'release-please.yml'}

QUOTED = re.compile(r"('(?:[^']*)')")
NAME = re.compile(r'[A-Za-z_][A-Za-z0-9_.]*')
FUNCTIONS = ('and', 'or', 'not', 'True', 'False', 'startsWith', 'fromJSON')


def evaluate(expression: str, context: dict[str, str]) -> object:
    """The `${{ }}` expressions of a concurrency block: names of the context, strings, `==`, `!=`, `!`, `&&`, `||`, `startsWith`, `fromJSON`, as GitHub reads them (a missing name is '')."""
    pieces = QUOTED.split(expression)
    python = ''
    for index, piece in enumerate(pieces):
        if index % 2:
            python += piece
            continue
        piece = piece.replace('&&', ' and ').replace('||', ' or ').replace('!=', '\0').replace('!', ' not ').replace('\0', '!=')
        python += NAME.sub(lambda found: found.group() if found.group() in FUNCTIONS else f'ctx.get({found.group()!r}, "")', piece)
    return eval(python, {'__builtins__': {}}, {'ctx': context, 'startsWith': lambda text, prefix: str(text).startswith(str(prefix)), 'fromJSON': json.loads})  # noqa: S307 - the workflows of this repository, in a test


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


class AnEditThatRunsNothingHasAGroupOfItsOwn(unittest.TestCase):
    """pr.yml and pr-changes.yml follow an edit that runs nothing (#2037, #2222). A run that queues behind one in progress takes the place of the run that
    waits in its group, whatever `cancel-in-progress` says, so such an edit shares no group with a run that tests code or reads the report."""

    def group(self, name: str, action: str, number: str = '7', **context: str) -> object:
        return group_and_cancel(load(name), {**event('pull_request', number), 'github.event.action': action, **context})

    def test_an_edit_of_the_body_is_not_in_the_group_of_a_push(self) -> None:
        for name in ('pr.yml', 'pr-changes.yml'):
            with self.subTest(name):
                self.assertNotEqual(self.group(name, 'edited')[0], self.group(name, 'synchronize')[0])
                self.assertNotEqual(self.group(name, 'edited')[0], self.group(name, 'opened')[0])
                self.assertNotEqual(self.group(name, 'edited', '7')[0], self.group(name, 'edited', '8')[0], 'two pull requests share the group of their edits')

    def test_a_push_cancels_the_older_run_and_a_newer_edit_the_older_edit(self) -> None:
        for name in ('pr.yml', 'pr-changes.yml'):
            with self.subTest(name):
                self.assertTrue(self.group(name, 'synchronize')[1])
                self.assertTrue(self.group(name, 'edited')[1])

    def test_a_new_base_is_in_the_group_of_the_checks_in_both_and_a_new_title_in_pr_changes_only(self) -> None:
        for name in ('pr.yml', 'pr-changes.yml'):
            with self.subTest(name):
                self.assertEqual(self.group(name, 'edited', **{'github.event.changes.base': 'x'})[0], self.group(name, 'synchronize')[0])
        self.assertEqual(self.group('pr-changes.yml', 'edited', **{'github.event.changes.title': 'x'})[0], self.group('pr-changes.yml', 'synchronize')[0])
        self.assertNotEqual(self.group('pr.yml', 'edited', **{'github.event.changes.title': 'x'})[0], self.group('pr.yml', 'synchronize')[0])

    def test_a_label_of_an_area_is_in_the_group_of_the_report_and_another_is_not(self) -> None:
        for action in ('labeled', 'unlabeled'):
            with self.subTest(action):
                same = self.group('pr-changes.yml', 'synchronize')[0]
                self.assertEqual(self.group('pr-changes.yml', action, **{'github.event.label.name': 'area:rust'})[0], same)
                self.assertNotEqual(self.group('pr-changes.yml', action, **{'github.event.label.name': 'merge-ready'})[0], same)

    def test_a_run_by_hand_is_in_the_group_of_its_branch(self) -> None:
        context = {**event('workflow_dispatch'), 'github.ref': 'refs/heads/test/keep-data-v1.2.3'}
        self.assertEqual(group_and_cancel(load('pr.yml'), context), ('pr-refs/heads/test/keep-data-v1.2.3', True))


class WhatGitHubDoesWithAGroup(unittest.TestCase):
    """The queue of a concurrency group as GitHub's documentation describes it, held against the sequence that left #2187 and #2235 without a check:
    a push cancels the run before it (which takes a moment to end), and an edit follows within seconds."""

    @staticmethod
    def runs_that_test_code(arrivals: list[tuple[str, object, bool]]) -> list[str]:
        """The runs that were not cancelled. A run arrives with its group and whether it cancels in progress. At most one run is running and one is pending
        in a group: a run that arrives while another is running or ending is pending, and takes the place of a pending one, whatever it cancels; one that
        cancels in progress also cancels the running run, which ends only after a moment."""
        running: dict[object, str] = {}
        pending: dict[object, str] = {}
        cancelled: set[str] = set()
        for name, group, cancels in arrivals:
            if group in pending:
                cancelled.add(pending.pop(group))
            if group in running:
                pending[group] = name
                if cancels:
                    cancelled.add(running[group])
            else:
                running[group] = name
        return [name for name, _, _ in arrivals if name not in cancelled]

    def arrivals(self, workflow: str, events: list[tuple[str, str, dict[str, str]]]) -> list[tuple[str, object, bool]]:
        document = load(workflow)
        return [(name, *group_and_cancel(document, {**event('pull_request', '7'), 'github.event.action': action, **context})) for name, action, context in events]

    SEQUENCE = [('earlier push', 'synchronize', {}), ('push', 'synchronize', {}), ('edit', 'edited', {})]

    def test_an_edit_that_follows_a_push_does_not_take_its_place(self) -> None:
        for workflow in ('pr.yml', 'pr-changes.yml'):
            with self.subTest(workflow):
                self.assertEqual(self.runs_that_test_code(self.arrivals(workflow, self.SEQUENCE)), ['push', 'edit'])

    def test_the_model_finds_the_loss_in_the_group_the_edit_used_to_share_with_the_push(self) -> None:
        shared = [('earlier push', 'pr-7', True), ('push', 'pr-7', True), ('edit', 'pr-7', False)]
        self.assertEqual(self.runs_that_test_code(shared), ['edit'], 'the push is the run that is lost')

    def test_a_push_still_replaces_the_one_before_it_and_a_newer_edit_the_older_edit(self) -> None:
        self.assertEqual(self.runs_that_test_code(self.arrivals('pr.yml', [('first', 'synchronize', {}), ('second', 'synchronize', {})])), ['second'])
        self.assertEqual(self.runs_that_test_code(self.arrivals('pr.yml', [('first', 'edited', {}), ('second', 'edited', {})])), ['second'])


def callees(name: str, seen: frozenset[str] = frozenset()) -> list[str]:
    """The workflows that `name` calls, and those they call, each once."""
    found: list[str] = []
    for job in (load(name).get('jobs') or {}).values():
        uses = job.get('uses', '')
        if not uses.startswith('./.github/workflows/'):
            continue
        callee = Path(uses).name
        if callee in seen or callee in found:
            continue
        found.append(callee)
        found.extend(inner for inner in callees(callee, seen | {name, callee}) if inner not in found)
    return found


class OtherRunsAreNeverCancelled(unittest.TestCase):
    def check(self, name: str, started_by: str, event_name: str) -> None:
        document = load(name)
        if name in ACTS_ON_THE_NEWEST_PUSH or 'concurrency' not in document:
            return
        with self.subTest(f'{name} (from {started_by}) on {event_name}'):
            first, cancels = group_and_cancel(document, event(event_name, sha='a'))
            second, _ = group_and_cancel(document, event(event_name, sha='b'))
            self.assertFalse(cancels, 'a later run cancels the verdict on an earlier commit')
            self.assertNotEqual(first, second, 'two commits share a group: a waiting run is replaced by the newer one')

    def test_a_push_or_a_merge_group_is_not_cancelled_and_has_its_own_group(self) -> None:
        for path in sorted(WORKFLOWS.glob('*.yml')):
            if path.name in ACTS_ON_THE_NEWEST_PUSH:
                continue  # it calls the release workflows with a tag, and their groups are the tag's
            for event_name in sorted(triggers(load(path.name)) & {'push', 'merge_group'}):
                self.check(path.name, path.name, event_name)
                for callee in callees(path.name):
                    self.check(callee, path.name, event_name)

    def test_a_workflow_started_by_a_pull_request_and_by_a_push_is_not_left_without_concurrency(self) -> None:
        for path in sorted(WORKFLOWS.glob('*.yml')):
            document = load(path.name)
            if {'pull_request', 'push'} <= triggers(document):
                with self.subTest(path.name):
                    self.assertIn('concurrency', document)


class TheCallees(unittest.TestCase):
    def test_a_workflow_is_followed_to_the_ones_it_calls_and_they_to_theirs(self) -> None:
        self.assertIn('rust.yml', callees('ci.yml'))
        self.assertIn('web.yml', callees('ci.yml'))
        self.assertEqual(callees('rust.yml'), [])

    def test_a_cancelling_group_in_a_called_workflow_is_found(self) -> None:
        import tempfile
        global WORKFLOWS
        original = WORKFLOWS
        with tempfile.TemporaryDirectory() as folder:
            WORKFLOWS = Path(folder)
            (WORKFLOWS / 'top.yml').write_text("on:\n  push:\njobs:\n  one:\n    uses: ./.github/workflows/mid.yml\n")
            (WORKFLOWS / 'mid.yml').write_text("on:\n  workflow_call:\njobs:\n  two:\n    uses: ./.github/workflows/leaf.yml\n")
            (WORKFLOWS / 'leaf.yml').write_text("on:\n  workflow_call:\nconcurrency:\n  group: leaf-${{ github.ref }}\n  cancel-in-progress: true\njobs:\n  x:\n    runs-on: y\n")
            try:
                self.assertEqual(callees('top.yml'), ['mid.yml', 'leaf.yml'])
                result = unittest.TestResult()
                suite = unittest.TestSuite([OtherRunsAreNeverCancelled('test_a_push_or_a_merge_group_is_not_cancelled_and_has_its_own_group')])
                suite.run(result)
            finally:
                WORKFLOWS = original
        self.assertFalse(result.wasSuccessful(), 'the cancelling group of a callee two levels down is not found')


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
