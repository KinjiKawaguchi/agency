"""scripts/ci/mutants_nightly.py: which Rust files the nightly run judges, in what order, and what it leaves for the next night (agency#3083).

    python3 -I -B -m unittest discover -s scripts/test -p test_mutants_nightly.py
"""
import contextlib
import io
import json
import pathlib
import subprocess
import sys
import tempfile
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts' / 'ci'))

import mutants_nightly as nightly  # noqa: E402

PROTO = 'crates/agency-proto/src/envelope.rs'
CLAIMS = 'crates/agency-core/src/claims.rs'
SIGNING = 'crates/agency-core/src/team/signing.rs'
CORE = 'crates/agency-core/src/limits.rs'
NODE = 'crates/agency-node/src/serve.rs'
ADAPTER = 'crates/agency-adapters/src/store.rs'
OTHER = 'tools/fold/src/main.rs'


def run_main(*arguments: str) -> str:
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        status = nightly.main(list(arguments))
    assert status == 0
    return out.getvalue()


class TierTests(unittest.TestCase):
    def test_every_area_has_its_tier(self):
        self.assertEqual([nightly.tier_of(path) for path in (PROTO, CLAIMS, CORE, NODE, ADAPTER, OTHER)], [1, 2, 3, 4, 5, 6])

    def test_each_state_file_of_the_core_is_a_tier_two_file(self):
        for name in ('owner_changes.rs', 'pending_root.rs', 'claims.rs', 'read_auth.rs'):
            with self.subTest(name):
                self.assertEqual(nightly.tier_of(f'crates/agency-core/src/{name}'), 2)

    def test_a_core_file_whose_path_names_a_key_a_signature_or_an_admission_is_tier_two(self):
        for path in ('crates/agency-core/src/agent_keys.rs', SIGNING, 'crates/agency-core/src/admission/mod.rs', 'crates/agency-core/src/Authn.rs'):
            with self.subTest(path):
                self.assertEqual(nightly.tier_of(path), 2)

    def test_the_words_are_read_in_the_path_below_the_crate_only(self):
        self.assertEqual(nightly.tier_of('crates/agency-core/src/limits.rs'), 3)
        self.assertEqual(nightly.tier_of('crates/agency-proto/src/limits.rs'), 1)

    def test_a_crate_whose_name_starts_like_a_tier_is_not_in_it(self):
        self.assertEqual(nightly.tier_of('crates/agency-proto-extra/src/lib.rs'), 6)
        self.assertEqual(nightly.tier_of('crates/agency-node-tools/src/lib.rs'), 6)

    def test_there_is_a_name_for_each_tier(self):
        self.assertEqual(len(nightly.TIER_NAMES), 6)


class OrderTests(unittest.TestCase):
    def test_the_tiers_come_first_then_the_older_change_then_the_name(self):
        counts = {NODE: 3, PROTO: 3, CORE: 3, 'crates/agency-core/src/b.rs': 3, 'crates/agency-core/src/a.rs': 3}
        ages = {CORE: 1, 'crates/agency-core/src/b.rs': 5, 'crates/agency-core/src/a.rs': 5}
        self.assertEqual(nightly.order(counts, ages), [PROTO, CORE, 'crates/agency-core/src/a.rs', 'crates/agency-core/src/b.rs', NODE])

    def test_a_file_with_no_mutant_is_not_in_the_order(self):
        self.assertEqual(nightly.order({PROTO: 0, NODE: 2}, {}), [NODE])

    def test_a_file_with_no_age_goes_first_of_its_tier(self):
        self.assertEqual(nightly.order({'crates/agency-core/src/b.rs': 1, 'crates/agency-core/src/a.rs': 1}, {'crates/agency-core/src/a.rs': 9}),
                         ['crates/agency-core/src/b.rs', 'crates/agency-core/src/a.rs'])


class ChooseTests(unittest.TestCase):
    def test_a_file_with_no_age_is_judged_before_a_file_of_age_one(self):
        self.assertEqual(nightly.order({'crates/agency-core/src/z.rs': 1, 'crates/agency-core/src/a.rs': 1}, {'crates/agency-core/src/a.rs': 1}),
                         ['crates/agency-core/src/z.rs', 'crates/agency-core/src/a.rs'])

    def test_a_first_file_exactly_the_size_of_the_budget_is_taken_and_ends_the_night(self):
        self.assertEqual(nightly.choose({PROTO: 10, NODE: 1}, {}, 10), ([PROTO], [NODE]))

    def test_files_are_taken_while_the_budget_lasts_and_the_rest_is_left(self):
        taken, left = nightly.choose({PROTO: 4, NODE: 4, ADAPTER: 4}, {}, 8)
        self.assertEqual((taken, left), ([PROTO, NODE], [ADAPTER]))

    def test_a_file_that_fills_the_budget_exactly_is_taken(self):
        self.assertEqual(nightly.choose({PROTO: 5}, {}, 5), ([PROTO], []))

    def test_a_file_that_does_not_fit_is_left_and_a_smaller_one_after_it_is_tried(self):
        taken, left = nightly.choose({PROTO: 6, NODE: 5, ADAPTER: 2}, {}, 8)
        self.assertEqual((taken, left), ([PROTO, ADAPTER], [NODE]))

    def test_a_first_file_larger_than_the_budget_is_taken_alone(self):
        taken, left = nightly.choose({PROTO: 50, NODE: 1}, {}, 10)
        self.assertEqual((taken, left), ([PROTO], [NODE]))

    def test_only_the_first_file_may_be_larger_than_the_budget(self):
        taken, left = nightly.choose({PROTO: 3, NODE: 50}, {}, 10)
        self.assertEqual((taken, left), ([PROTO], [NODE]))

    def test_nothing_changed_takes_nothing(self):
        self.assertEqual(nightly.choose({}, {}, 10), ([], []))


class DiffTests(unittest.TestCase):
    def test_the_path_is_what_follows_the_first_b_slash_and_the_folder_of_a_file_is_what_follows_its_last_slash(self):
        self.assertEqual(list(nightly.split_diff('diff --git a/x b/dir b/f.rs\n+1\n')), ['dir b/f.rs'])
        self.assertEqual(nightly.tier_of('crates/agency-core/src/deep/er/claims.rs'), 2)
        self.assertEqual(nightly.tier_of('crates/agency-core/src/a/b/c/limits.rs'), 3)

    def test_a_diff_is_split_by_the_file_it_has_now(self):
        text = 'diff --git a/x.rs b/x.rs\n+one\ndiff --git a/old.rs b/y.rs\n+two\n'
        self.assertEqual(nightly.split_diff(text), {'x.rs': 'diff --git a/x.rs b/x.rs\n+one\n', 'y.rs': 'diff --git a/old.rs b/y.rs\n+two\n'})

    def test_lines_before_the_first_file_are_dropped(self):
        self.assertEqual(nightly.split_diff('noise\ndiff --git a/x.rs b/x.rs\n+one\n'), {'x.rs': 'diff --git a/x.rs b/x.rs\n+one\n'})

    def test_the_mutants_are_counted_for_each_file(self):
        self.assertEqual(nightly.mutants_by_file([{'file': 'a.rs'}, {'file': 'b.rs'}, {'file': 'a.rs'}]), {'a.rs': 2, 'b.rs': 1})


class StateTests(unittest.TestCase):
    def test_no_file_is_the_first_night(self):
        self.assertEqual(nightly.read_state(''), {'head': None, 'pending': {}})
        self.assertEqual(nightly.read_state('/no/such/state.json'), {'head': None, 'pending': {}})

    def test_a_state_is_read_as_it_was_written(self):
        with tempfile.TemporaryDirectory() as folder:
            path = pathlib.Path(folder) / 'state.json'
            path.write_text(json.dumps({'head': 'abc', 'pending': {'a.rs': 'def'}, 'extra': 1}))
            self.assertEqual(nightly.read_state(str(path)), {'head': 'abc', 'pending': {'a.rs': 'def'}})

    def test_a_state_with_no_pending_files_has_an_empty_table(self):
        with tempfile.TemporaryDirectory() as folder:
            path = pathlib.Path(folder) / 'state.json'
            path.write_text(json.dumps({'head': 'abc', 'pending': None}))
            self.assertEqual(nightly.read_state(str(path))['pending'], {})

    def test_what_a_night_left_is_the_files_over_budget_and_the_files_not_answered(self):
        selection = {'taken': ['a.rs', 'b.rs', 'c.rs'], 'left': {'z.rs': 'old'}, 'counts': {'a.rs': 2, 'b.rs': 3, 'c.rs': 1}}
        files = {'a.rs': {'base': 'ba'}, 'b.rs': {'base': 'bb'}, 'c.rs': {'base': 'bc'}}
        self.assertEqual(nightly.next_pending(selection, files, {'a.rs': 2, 'b.rs': 2}), {'z.rs': 'old', 'b.rs': 'bb', 'c.rs': 'bc'})

    def test_a_file_with_every_mutant_answered_is_done_and_one_with_more_answers_too(self):
        selection = {'taken': ['a.rs'], 'left': {}, 'counts': {'a.rs': 2}}
        self.assertEqual(nightly.next_pending(selection, {'a.rs': {'base': 'x'}}, {'a.rs': 2}), {})
        self.assertEqual(nightly.next_pending(selection, {'a.rs': {'base': 'x'}}, {'a.rs': 3}), {})

    def test_the_mutant_of_a_file_is_told_by_its_name(self):
        self.assertEqual(nightly.mutant_file('crates/a/src/b.rs:12:5: replace x with y'), 'crates/a/src/b.rs')
        self.assertEqual(nightly.mutant_file('b.rs:12:5: replace a:b with c:d'), 'b.rs')


def outcome(name: str, summary: str) -> dict:
    return {'scenario': {'Mutant': {'name': name}}, 'summary': summary}


class AnsweredTests(unittest.TestCase):
    def write(self, folder: str, name: str, outcomes: list) -> pathlib.Path:
        shard = pathlib.Path(folder) / name
        shard.mkdir()
        (shard / 'outcomes.json').write_text(json.dumps({'outcomes': outcomes}))
        return shard

    def test_the_answers_of_every_shard_are_counted_for_each_file(self):
        with tempfile.TemporaryDirectory() as folder:
            one = self.write(folder, 'one', [outcome('a.rs:1:1: x', 'CaughtMutant'), outcome('a.rs:2:1: x', 'MissedMutant'), outcome('b.rs:1:1: x', 'Unviable')])
            two = self.write(folder, 'two', [outcome('a.rs:3:1: x', 'Timeout')])
            self.assertEqual(nightly.answered_by_file([one, two]), {'a.rs': 3, 'b.rs': 1})

    def test_a_mutant_not_confirmed_and_the_baseline_are_not_answers(self):
        with tempfile.TemporaryDirectory() as folder:
            shard = self.write(folder, 'one', [outcome('a.rs:1:1: x', 'Unconfirmed'), {'scenario': 'Baseline', 'summary': 'Success'}])
            self.assertEqual(nightly.answered_by_file([shard]), {})

    def test_a_shard_that_wrote_nothing_answers_nothing(self):
        with tempfile.TemporaryDirectory() as folder:
            self.assertEqual(nightly.answered_by_file([pathlib.Path(folder) / 'none']), {})


def git(repo: str, *arguments: str) -> str:
    return subprocess.run(['git', '-C', repo, '-c', 'user.name=t', '-c', 'user.email=t@example.com', '-c', 'commit.gpgsign=false', *arguments],
                          check=True, capture_output=True, text=True).stdout.strip()


class CommandTests(unittest.TestCase):
    """The three commands over a small repository and what cargo-mutants would list."""

    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.addCleanup(self.folder.cleanup)
        self.repo = str(pathlib.Path(self.folder.name) / 'repo')
        pathlib.Path(self.repo).mkdir()
        git(self.repo, 'init', '-q')
        self.commit({'crates/agency-proto/src/a.rs': 'one\n', 'crates/agency-node/src/b.rs': 'one\n', 'README.md': 'one\n'}, 1000)
        self.first = git(self.repo, 'rev-parse', 'HEAD')
        self.commit({'crates/agency-proto/src/a.rs': 'one\ntwo\n', 'crates/agency-node/src/b.rs': 'one\ntwo\n', 'README.md': 'two\n'}, 2000)
        self.second = git(self.repo, 'rev-parse', 'HEAD')
        self.plan = str(pathlib.Path(self.folder.name) / 'plan')

    def commit(self, files: dict, stamp: int) -> None:
        for name, text in files.items():
            path = pathlib.Path(self.repo) / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text)
        git(self.repo, 'add', '-A')
        subprocess.run(['git', '-C', self.repo, '-c', 'user.name=t', '-c', 'user.email=t@example.com', '-c', 'commit.gpgsign=false', 'commit', '-q', '-m', 'c'],
                       check=True, env={'GIT_COMMITTER_DATE': f'@{stamp} +0000', 'GIT_AUTHOR_DATE': f'@{stamp} +0000', 'PATH': '/usr/bin:/bin'})

    def diffs(self, state: str = '') -> str:
        return run_main('diffs', '--repo', self.repo, '--head', self.second, '--state', state, '--first-since', self.first, '--out', self.plan)

    def test_the_first_night_judges_what_changed_since_the_given_commit_and_only_rust(self):
        self.assertEqual(self.diffs().strip(), f'base={self.first}')
        files = json.loads((pathlib.Path(self.plan) / 'files.json').read_text())
        self.assertEqual(sorted(files), ['crates/agency-node/src/b.rs', 'crates/agency-proto/src/a.rs'])
        self.assertEqual(files['crates/agency-proto/src/a.rs'], {'base': self.first, 'age': 1000})
        combined = (pathlib.Path(self.plan) / 'combined.diff').read_text()
        self.assertIn('+two', combined)
        self.assertNotIn('README', combined)

    def test_a_later_night_judges_from_the_head_of_the_last_one_and_a_pending_file_from_its_old_base(self):
        self.commit({'crates/agency-adapters/src/c.rs': 'one\n'}, 3000)
        self.second = git(self.repo, 'rev-parse', 'HEAD')
        state = pathlib.Path(self.folder.name) / 'state.json'
        state.write_text(json.dumps({'head': self.first.replace(self.first, git(self.repo, 'rev-parse', 'HEAD~1')), 'pending': {'crates/agency-proto/src/a.rs': self.first}}))
        self.assertEqual(self.diffs(str(state)).strip(), f'base={git(self.repo, "rev-parse", "HEAD~1")}')
        files = json.loads((pathlib.Path(self.plan) / 'files.json').read_text())
        self.assertEqual(sorted(files), ['crates/agency-adapters/src/c.rs', 'crates/agency-proto/src/a.rs'])
        self.assertEqual(files['crates/agency-proto/src/a.rs']['base'], self.first)
        self.assertEqual(files['crates/agency-adapters/src/c.rs']['base'], git(self.repo, 'rev-parse', 'HEAD~1'))
        self.assertIn('+two', (pathlib.Path(self.plan) / 'combined.diff').read_text())

    def test_a_pending_file_with_no_change_left_is_dropped(self):
        state = pathlib.Path(self.folder.name) / 'state.json'
        state.write_text(json.dumps({'head': self.second, 'pending': {'crates/agency-proto/src/a.rs': self.second}}))
        self.diffs(str(state))
        self.assertEqual(json.loads((pathlib.Path(self.plan) / 'files.json').read_text()), {})
        self.assertEqual((pathlib.Path(self.plan) / 'combined.diff').read_text(), '')

    def choose(self, budget: int, listed: list) -> tuple[str, dict]:
        self.diffs()
        listing = pathlib.Path(self.plan) / 'listed.json'
        listing.write_text(json.dumps(listed))
        summary = run_main('choose', '--files', f'{self.plan}/files.json', '--listed', str(listing), '--diff', f'{self.plan}/combined.diff', '--budget', str(budget), '--out', self.plan)
        return summary, json.loads((pathlib.Path(self.plan) / 'selection.json').read_text())

    def test_the_budget_takes_the_protocol_first_and_names_what_is_left(self):
        listed = [{'file': 'crates/agency-proto/src/a.rs'}] * 3 + [{'file': 'crates/agency-node/src/b.rs'}] * 3
        summary, selection = self.choose(4, listed)
        self.assertEqual(selection['taken'], ['crates/agency-proto/src/a.rs'])
        self.assertEqual(selection['left'], {'crates/agency-node/src/b.rs': self.first})
        self.assertEqual(selection['counts'], {'crates/agency-proto/src/a.rs': 3, 'crates/agency-node/src/b.rs': 3})
        self.assertIn('3 of the 6 that the Rust lines changed', summary)
        self.assertIn('| 1. the protocol crate | 3 mutants | 0 mutants |', summary)
        self.assertIn('| 4. the node | 0 mutants | 3 mutants |', summary)
        self.assertIn('- `crates/agency-node/src/b.rs` (3 mutants)', summary)
        self.assertIn('Files left for the next night, before the files that change then:', summary)
        judged = (pathlib.Path(self.plan) / 'judged.diff').read_text()
        self.assertIn('agency-proto', judged)
        self.assertNotIn('agency-node', judged)

    def test_with_room_for_everything_nothing_is_left_and_no_table_row_is_empty(self):
        summary, selection = self.choose(10, [{'file': 'crates/agency-proto/src/a.rs'}])
        self.assertEqual(selection['left'], {})
        self.assertNotIn('Files left', summary)
        self.assertNotIn('the node', summary)

    def test_a_listing_with_nothing_in_it_chooses_nothing(self):
        _, selection = self.choose(10, [])
        self.assertEqual((selection['taken'], selection['left']), ([], {}))
        self.assertEqual((pathlib.Path(self.plan) / 'judged.diff').read_text(), '')

    def test_a_file_the_listing_names_and_the_change_does_not_is_ignored(self):
        _, selection = self.choose(10, [{'file': 'crates/agency-proto/src/other.rs'}])
        self.assertEqual(selection['taken'], [])

    def test_the_state_of_the_night_names_the_head_and_what_is_pending(self):
        listed = [{'file': 'crates/agency-proto/src/a.rs'}] * 2 + [{'file': 'crates/agency-node/src/b.rs'}] * 5
        self.choose(3, listed)
        shard = pathlib.Path(self.folder.name) / 'shard'
        shard.mkdir()
        (shard / 'outcomes.json').write_text(json.dumps({'outcomes': [outcome('crates/agency-proto/src/a.rs:1:1: x', 'CaughtMutant')]}))
        out = pathlib.Path(self.folder.name) / 'state-out.json'
        said = run_main('state', '--selection', f'{self.plan}/selection.json', '--files', f'{self.plan}/files.json', '--head', self.second, '--shards', str(shard), '--out', str(out))
        self.assertEqual(json.loads(out.read_text()),
                         {'head': self.second, 'pending': {'crates/agency-node/src/b.rs': self.first, 'crates/agency-proto/src/a.rs': self.first}})
        self.assertEqual(said.strip(), '2 files are left for the next night')

    def test_the_files_written_are_compact_json_with_sorted_keys_in_a_folder_made_when_it_is_missing_and_kept_when_it_is_there(self):
        self.plan = str(pathlib.Path(self.folder.name) / 'deep' / 'plan')
        self.diffs()
        self.diffs()
        self.assertEqual((pathlib.Path(self.plan) / 'files.json').read_text(),
                         json.dumps({'crates/agency-node/src/b.rs': {'base': self.first, 'age': 1000}, 'crates/agency-proto/src/a.rs': {'base': self.first, 'age': 1000}}))
        self.choose(10, [{'file': 'crates/agency-proto/src/a.rs'}])
        self.assertEqual((pathlib.Path(self.plan) / 'selection.json').read_text(),
                         json.dumps({'taken': ['crates/agency-proto/src/a.rs'], 'left': {}, 'counts': {'crates/agency-proto/src/a.rs': 1}, 'budget': 10}))
        out = pathlib.Path(self.folder.name) / 'state-out.json'
        run_main('state', '--selection', f'{self.plan}/selection.json', '--files', f'{self.plan}/files.json', '--head', 'H', '--out', str(out))
        self.assertEqual(out.read_text(), '{"head": "H", "pending": {"crates/agency-proto/src/a.rs": "%s"}}' % self.first)

    def test_a_choice_in_a_folder_that_is_not_there_makes_it(self):
        self.diffs()
        listing = pathlib.Path(self.plan) / 'listed.json'
        listing.write_text('[]')
        out = pathlib.Path(self.folder.name) / 'more' / 'out'
        run_main('choose', '--files', f'{self.plan}/files.json', '--listed', str(listing), '--diff', f'{self.plan}/combined.diff', '--budget', '1', '--out', str(out))
        run_main('choose', '--files', f'{self.plan}/files.json', '--listed', str(listing), '--diff', f'{self.plan}/combined.diff', '--budget', '1', '--out', str(out))
        self.assertTrue((out / 'selection.json').is_file())

    def test_a_commit_git_does_not_know_stops_the_run(self):
        with self.assertRaises(subprocess.CalledProcessError):
            run_main('diffs', '--repo', self.repo, '--head', 'no-such-commit', '--first-since', self.first, '--out', self.plan)

    def test_every_option_a_command_needs_is_required(self):
        whole = {'diffs': ['--head', 'h', '--first-since', 's', '--out', 'o'],
                 'choose': ['--files', 'f', '--listed', 'l', '--diff', 'd', '--budget', '1', '--out', 'o'],
                 'state': ['--selection', 's', '--files', 'f', '--head', 'h', '--out', 'o']}
        for command, options in whole.items():
            for at in range(0, len(options), 2):
                with self.subTest(command=command, missing=options[at]), contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
                    nightly.main([command, *options[:at], *options[at + 2:]])
        with contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
            nightly.main([])

    def test_run_as_a_script_it_prints_its_answer_and_ends_well(self):
        result = subprocess.run([sys.executable, '-I', '-B', str(ROOT / 'scripts' / 'ci' / 'mutants_nightly.py'), 'diffs', '--repo', self.repo, '--head', self.second,
                                 '--first-since', self.first, '--out', self.plan], capture_output=True, text=True, check=False)
        self.assertEqual((result.returncode, result.stdout.strip()), (0, f'base={self.first}'))

    def test_the_pending_files_are_written_in_name_order_whatever_order_they_were_found_in(self):
        folder = pathlib.Path(self.folder.name)
        (folder / 'sel.json').write_text(json.dumps({'taken': ['a.rs'], 'left': {'z.rs': 'old'}, 'counts': {'a.rs': 1}}))
        (folder / 'fil.json').write_text(json.dumps({'a.rs': {'base': 'new'}}))
        run_main('state', '--selection', str(folder / 'sel.json'), '--files', str(folder / 'fil.json'), '--head', 'H', '--out', str(folder / 'o.json'))
        self.assertEqual((folder / 'o.json').read_text(), '{"head": "H", "pending": {"a.rs": "new", "z.rs": "old"}}')

    def test_a_night_whose_shards_all_failed_leaves_every_file_taken(self):
        self.choose(10, [{'file': 'crates/agency-proto/src/a.rs'}])
        out = pathlib.Path(self.folder.name) / 'state-out.json'
        run_main('state', '--selection', f'{self.plan}/selection.json', '--files', f'{self.plan}/files.json', '--head', self.second, '--out', str(out))
        self.assertEqual(json.loads(out.read_text())['pending'], {'crates/agency-proto/src/a.rs': self.first})


if __name__ == '__main__':
    unittest.main()
