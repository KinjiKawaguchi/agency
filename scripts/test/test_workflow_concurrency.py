"""A new push to a pull request cancels the runs it supersedes, and nothing else is cancelled.

Runner time is shared, so a pull request's older runs must not go on after its head moved. But a run for a commit of main (a push) or for a merge group
is a verdict on that commit, and a later one must not cancel it, nor push it out of the queue: GitHub keeps one running and one waiting run
per group, and a newer waiting run replaces the older one, so those runs get a group of their own (the commit). A run by hand is not cancelled,
but two of them on one commit share that group, and the newer replaces the one that waits. The exception is the run after a push to main of the
workflows in TESTS_ONLY_THE_NEWEST_PUSH (`ci.yml` and the ones that run only on main): a train puts several commits on main at once, and only the newest
is tested. The two in KEEPS_THE_RUN_THAT_HAS_STARTED have one running and one waiting run after a push to main, and none is cancelled: the run saves the
caches of main at its end.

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
# Workflows whose runs on push are about the newest commit of main only: a train puts several commits on main at once, and the checks of each would run side by
# side. Their calls (the workflows they call) are still verdicts of their own, and a merge group or a run by hand is not cancelled.
TESTS_ONLY_THE_NEWEST_PUSH = {'ci.yml', 'apple-optimized.yml', 'desktop-windows.yml', 'desktop-prototype.yml', 'proto-kani.yml'}
# Workflows whose run after a push to main saves caches and has no night's run to renew them: the newest run waits for the one that is running, and a waiting
# one is replaced by a newer, but a run that has started is not cancelled.
KEEPS_THE_RUN_THAT_HAS_STARTED = {'android-inbox.yml', 'android-protocol.yml'}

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


def event(name: str, number: str = '', sha: str = 'a', inputs_tag: str = '', workflow: str = 'w', ref: str = 'refs/heads/main') -> dict[str, str]:
    """What a workflow sees when `name` starts it: a pull request has its number and a merge ref; the rest have the branch (`ref`) and a commit.

    `workflow` is the name of the workflow that was started: a called workflow sees its caller's, not its own."""
    context = {'github.event_name': name, 'github.workflow': workflow, 'github.sha': sha, 'inputs.tag': inputs_tag}
    if name == 'pull_request':
        context.update({'github.event.pull_request.number': number, 'github.ref': f'refs/pull/{number}/merge'})
    elif name == 'merge_group':
        context['github.ref'] = f'refs/heads/gh-readonly-queue/main/pr-1-{sha}'
    else:
        context['github.ref'] = ref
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


class AnEditOrALabelWaitsForTheRunInsteadOfCancellingIt(unittest.TestCase):
    """pr.yml and pr-changes.yml follow an edit that runs nothing (#2037): it must not cancel the run it repeats the result of."""

    def cancels(self, name: str, action: str, **context: str) -> bool:
        return group_and_cancel(load(name), {**event('pull_request', '7'), 'github.event.action': action, **context})[1]

    def group(self, name: str, action: str, **context: str) -> object:
        return group_and_cancel(load(name), {**event('pull_request', '7'), 'github.event.action': action, **context})[0]

    def test_an_edit_of_the_body_and_a_label_no_check_reads_are_in_a_group_of_their_own_in_pr_changes_and_a_push_is_in_the_pull_requests(self) -> None:
        """In the group of a push, such an event takes the place of the push's own run while that one waits, and the report of the push never runs (#3265)."""
        push = self.group('pr-changes.yml', 'synchronize')
        self.assertNotEqual(self.group('pr-changes.yml', 'edited'), push)
        self.assertNotEqual(self.group('pr-changes.yml', 'labeled', **{'github.event.label.name': 'merge-ready'}), push)
        self.assertEqual(self.group('pr-changes.yml', 'edited', **{'github.event.changes.title': 'x'}), push)
        self.assertEqual(self.group('pr-changes.yml', 'labeled', **{'github.event.label.name': 'area:rust'}), push)
        self.assertTrue(self.cancels('pr-changes.yml', 'synchronize'))
        self.assertTrue(self.cancels('pr-changes.yml', 'edited'), 'a newer edit replaces an older one')

    def test_an_edit_of_the_body_is_in_a_group_of_its_own_in_pr_yml_and_a_push_and_a_new_base_are_in_the_pull_requests(self) -> None:
        """In the group of a push, an edit takes the place of the push's own run while that one waits, and its checks never run (agency#2222)."""
        push = self.group('pr.yml', 'synchronize')
        self.assertNotEqual(self.group('pr.yml', 'edited'), push)
        self.assertEqual(self.group('pr.yml', 'edited', **{'github.event.changes.base': 'x'}), push)
        self.assertTrue(self.cancels('pr.yml', 'edited'), 'a newer edit replaces an older one')
        self.assertTrue(self.cancels('pr.yml', 'synchronize'))

    def test_a_new_base_cancels_in_both_and_a_new_title_in_pr_changes_only(self) -> None:
        for name in ('pr.yml', 'pr-changes.yml'):
            with self.subTest(name):
                self.assertTrue(self.cancels(name, 'edited', **{'github.event.changes.base': 'x'}))
        self.assertTrue(self.cancels('pr-changes.yml', 'edited', **{'github.event.changes.title': 'x'}))

    def test_a_label_of_an_area_is_in_the_group_of_the_push_and_another_label_is_not(self) -> None:
        push = self.group('pr-changes.yml', 'synchronize')
        for action in ('labeled', 'unlabeled'):
            with self.subTest(action):
                self.assertEqual(self.group('pr-changes.yml', action, **{'github.event.label.name': 'area:rust'}), push)
                self.assertNotEqual(self.group('pr-changes.yml', action, **{'github.event.label.name': 'merge-ready'}), push)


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
        if started_by == name and name in TESTS_ONLY_THE_NEWEST_PUSH | KEEPS_THE_RUN_THAT_HAS_STARTED and event_name == 'push':
            return  # NewestPushToMain
        caller = load(started_by).get('name', started_by)
        with self.subTest(f'{name} (from {started_by}) on {event_name}'):
            first, cancels = group_and_cancel(document, event(event_name, sha='a', workflow=caller))
            second, _ = group_and_cancel(document, event(event_name, sha='b', workflow=caller))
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


class OnlyTheNewestCommitOfMainIsTested(unittest.TestCase):
    """ci.yml on a push to main: one group, and a newer push cancels the older run; a merge group and a run by hand keep a group of their own."""

    def test_a_push_to_main_cancels_the_run_of_the_commit_before_it(self) -> None:
        for name in ('ci.yml',):
            with self.subTest(name):
                first, cancels = group_and_cancel(load(name), event('push', sha='a'))
                second, _ = group_and_cancel(load(name), event('push', sha='b'))
                self.assertTrue(cancels, 'a newer push to main leaves the older run going')
                self.assertEqual(first, second, 'two commits of main are in two groups: the older run is not cancelled')

    def test_the_group_of_main_is_not_the_group_of_a_pull_request_or_a_commit(self) -> None:
        document = load('ci.yml')
        main, _ = group_and_cancel(document, event('push', sha='a'))
        self.assertNotEqual(main, group_and_cancel(document, event('pull_request', '7', sha='a'))[0])
        self.assertNotEqual(main, group_and_cancel(document, event('merge_group', sha='a'))[0])
        self.assertNotEqual(main, group_and_cancel(document, event('workflow_dispatch', sha='a'))[0])

    def test_a_merge_group_and_a_run_by_hand_are_not_cancelled_and_have_a_group_for_each_commit(self) -> None:
        for event_name in ('merge_group', 'workflow_dispatch'):
            with self.subTest(event_name):
                first, cancels = group_and_cancel(load('ci.yml'), event(event_name, sha='a'))
                second, _ = group_and_cancel(load('ci.yml'), event(event_name, sha='b'))
                self.assertFalse(cancels)
                self.assertNotEqual(first, second)

    def test_what_ci_yml_calls_still_never_cancels_a_verdict(self) -> None:
        for callee in callees('ci.yml'):
            document = load(callee)
            if 'concurrency' in document:
                with self.subTest(callee):
                    self.assertFalse(group_and_cancel(document, event('push', sha='a'))[1])


class NewestPushToMain(unittest.TestCase):
    """The workflows that run on a push to main and are not ci.yml: the run of an older commit of a train is replaced by the one of the newest, or, for the
    two that save caches and run on no schedule, one run goes on and one waits. Nothing else changes: a night's run, a run by hand, a merge group and a
    call by another workflow (a release of the same commit) keep the commit's group and are never cancelled by a push."""

    ONLY_ON_MAIN = sorted(TESTS_ONLY_THE_NEWEST_PUSH - {'ci.yml'})
    BOTH = ONLY_ON_MAIN + sorted(KEEPS_THE_RUN_THAT_HAS_STARTED)

    def started_by_itself(self, name: str, sha: str = 'a', **more: str) -> tuple[object, bool]:
        document = load(name)
        return group_and_cancel(document, event('push', sha=sha, workflow=document['name'], **more))

    def test_a_push_to_main_cancels_the_run_of_the_commit_before_it(self) -> None:
        for name in self.ONLY_ON_MAIN:
            with self.subTest(name):
                first, cancels = self.started_by_itself(name, 'a')
                second, _ = self.started_by_itself(name, 'b')
                self.assertTrue(cancels, 'a newer push to main leaves the older run going')
                self.assertEqual(first, second, 'two commits of main are in two groups: the older run is not cancelled')

    def test_the_two_that_save_caches_keep_the_run_that_has_started_and_replace_the_one_that_waits(self) -> None:
        for name in sorted(KEEPS_THE_RUN_THAT_HAS_STARTED):
            with self.subTest(name):
                first, cancels = self.started_by_itself(name, 'a')
                second, _ = self.started_by_itself(name, 'b')
                self.assertFalse(cancels, 'a push to main cancels a run that has started, and it may not have saved the caches')
                self.assertEqual(first, second, 'two commits of main are in two groups: every run of a train waits side by side')

    def test_a_pull_request_a_merge_group_and_a_commit_are_other_groups_than_main(self) -> None:
        for name in self.BOTH:
            document = load(name)
            main, _ = self.started_by_itself(name)
            with self.subTest(name):
                self.assertNotEqual(main, group_and_cancel(document, event('pull_request', '7', workflow='pr'))[0])
                self.assertNotEqual(main, group_and_cancel(document, event('merge_group', workflow='pr'))[0])
                self.assertNotEqual(main, group_and_cancel(document, event('workflow_dispatch', workflow=document['name']))[0])

    def test_a_night_a_hand_a_merge_group_and_a_tag_keep_the_commits_group_and_are_not_cancelled(self) -> None:
        for name in self.BOTH:
            document = load(name)
            started = triggers(document) & {'schedule', 'workflow_dispatch', 'merge_group'}
            for event_name in sorted(started) + ['push on a tag']:
                with self.subTest(f'{name} on {event_name}'):
                    context = (lambda sha: event('push', sha=sha, workflow=document['name'], ref='refs/tags/v1.0.0')) if event_name == 'push on a tag' \
                        else (lambda sha: event(event_name, sha=sha, workflow=document['name']))
                    first, cancels = group_and_cancel(document, context('a'))
                    second, _ = group_and_cancel(document, context('b'))
                    self.assertFalse(cancels, 'a later run cancels the verdict on an earlier commit')
                    self.assertNotEqual(first, second, 'two commits share a group: a waiting run is replaced by the newer one')

    def test_a_call_by_another_workflow_is_the_verdict_it_was_made_for_even_on_a_push_to_main(self) -> None:
        # The Windows checks and a release call desktop-prototype.yml on a push to main (or a tag), and a called workflow sees its caller's name.
        for name in self.BOTH:
            for caller in sorted({'desktop-windows', 'Release please', 'pr'} - {load(name)['name']}):
                with self.subTest(f'{name} called by {caller}'):
                    first, cancels = group_and_cancel(load(name), event('push', sha='a', workflow=caller))
                    second, _ = group_and_cancel(load(name), event('push', sha='b', workflow=caller))
                    self.assertFalse(cancels)
                    self.assertNotEqual(first, second)

    def test_a_workflow_with_a_night_that_is_not_started_by_one_has_the_name_the_group_reads(self) -> None:
        for name in self.BOTH:
            self.assertIn(f"github.workflow == '{load(name)['name']}'", load(name)['concurrency']['group'], 'a renamed workflow no longer finds its own push')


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
