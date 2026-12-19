"""scripts/ci/mutants_kotlin.py: the mutants of the Kotlin lines a change adds, from PIT's report (agency#3673).

    python3 -I -B -m unittest discover -s scripts/test -p test_mutants_kotlin.py

The report is read in a small repository made for each case, with the sources the mutants point at; the XML has the shape PIT 1.17 writes.
"""
from __future__ import annotations

import contextlib
import dataclasses
import io
import os
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE.parent / 'ci'))

import mutants_kotlin as mk  # noqa: E402

SOURCE = 'android/client/src/main/kotlin/agency/android/client/outcomes/Reader.kt'
TEXT = '''package agency.android.client.outcomes

fun unit(word: String) = when (word) {
    "money" -> 1
    else -> 0
}

fun status(code: Int) = when (code) {
    in 200..299 -> "read"
    else -> "failed"
}

fun number(value: Double): Double {
    require(value.isFinite())
    // mutants: skip next line: only a log line
    println(value)
    return value
}
'''


def diff_for(path: str, first: int, count: int) -> str:
    return f'diff --git a/{path} b/{path}\n--- a/{path}\n+++ b/{path}\n@@ -0,0 +{first},{count} @@\n' + ''.join('+x\n' for _ in range(count))


def mutation(line: int, status: str, mutator: str, description: str, source: str = 'Reader.kt', klass: str = 'agency.android.client.outcomes.ReaderKt') -> str:
    return (f"<mutation detected='{str(status == 'KILLED').lower()}' status='{status}' numberOfTestsRun='1'><sourceFile>{source}</sourceFile>"
            f"<mutatedClass>{klass}</mutatedClass><mutatedMethod>m</mutatedMethod><methodDescription>()V</methodDescription><lineNumber>{line}</lineNumber>"
            f"<mutator>org.pitest.mutationtest.engine.gregor.mutators.{mutator}</mutator><indexes><index>1</index></indexes><blocks><block>0</block></blocks>"
            f"<killingTest/><description>{description}</description></mutation>")


def report(*mutations: str) -> str:
    return '<?xml version="1.0" encoding="UTF-8"?>\n<mutations partial="true">\n' + '\n'.join(mutations) + '\n</mutations>\n'


class Repository:
    """A temporary repository with the source the mutants point at."""

    def __init__(self, files: dict[str, str] | None = None) -> None:
        self.folder = tempfile.TemporaryDirectory()
        self.root = Path(self.folder.name)
        for name, text in (files if files is not None else {SOURCE: TEXT}).items():
            (self.root / name).parent.mkdir(parents=True, exist_ok=True)
            (self.root / name).write_text(text, encoding='utf-8')

    def __enter__(self) -> 'Repository':
        self.patch = mock.patch.object(mk, 'ROOT', self.root)
        self.patch.start()
        return self

    def __exit__(self, *error: object) -> None:
        self.patch.stop()
        self.folder.cleanup()


def judged(xml: str, diff: str = diff_for(SOURCE, 1, 18)) -> tuple[list[tuple[int, str, str]], int]:
    with Repository():
        kept, left_out = mk.judged(mk.read_mutants(xml), diff)
    return [(m.line, m.status, m.mutator) for m in kept], left_out


def blocking_report(files: dict[str, str], diff: str, xml: str) -> tuple[int, str]:
    """The exit code and the summary of `report` with blocking asked for, over files in a temporary repository."""
    with Repository(files) as repository:
        (repository.root / 'change.diff').write_text(diff)
        (repository.root / 'mutations.xml').write_text(xml)
        out = io.StringIO()
        with mock.patch.dict(os.environ, {'MUTANTS_BLOCKING': '1'}), contextlib.redirect_stdout(out):
            code = mk.main(['mutants_kotlin.py', 'report', str(repository.root / 'change.diff'), str(repository.root / 'mutations.xml')])
    return code, out.getvalue()


class TheChangedFiles(unittest.TestCase):
    def test_only_the_main_kotlin_sources_of_a_jvm_module_count(self) -> None:
        diff = ''.join((diff_for(SOURCE, 3, 2), diff_for('android/client/src/test/kotlin/agency/X.kt', 1, 1),
                        diff_for('android/inbox/src/main/kotlin/agency/Y.kt', 1, 1), diff_for('android/client/src/main/kotlin/agency/Z.java', 1, 1),
                        diff_for('android/client/build.gradle.kts', 1, 1)))
        self.assertEqual(mk.added_lines(diff), {SOURCE: {3, 4}})

    def test_a_hunk_that_adds_nothing_adds_no_line(self) -> None:
        self.assertEqual(mk.added_lines(diff_for(SOURCE, 3, 0)), {})

    def test_each_file_gives_its_package_and_name_and_the_classes_are_sorted(self) -> None:
        other = 'android/client/src/main/kotlin/agency/android/client/Api.kt'
        self.assertEqual(mk.classes(diff_for(SOURCE, 1, 1) + diff_for(other, 2, 1)), 'agency.android.client.Api*,agency.android.client.outcomes.Reader*')
        self.assertEqual(mk.classes(diff_for('android/inbox/src/main/kotlin/a/B.kt', 1, 1)), '')

    def test_a_class_that_is_not_named_after_its_file_is_given_to_pit_as_well(self) -> None:
        # `About` lives in Compatibility.kt: with only `Compatibility*` PIT never mutated it, and its lines passed with no mutant.
        path = 'android/client/src/main/kotlin/agency/android/client/node/Compatibility.kt'
        text = ('@file:JvmName("Rules")\npackage agency.android.client.node\n\ndata class AppRelease(val version: String)\n\ninternal sealed interface Contracts\n\n'
                'class About {\n    class Inner\n}\n\nobject ClientApiRange\n\nfun helper() = 1\n')
        with Repository({path: text}):
            patterns = mk.classes(diff_for(path, 4, 1)).split(',')
        self.assertEqual(patterns, ['agency.android.client.node.About*', 'agency.android.client.node.AppRelease*', 'agency.android.client.node.ClientApiRange*',
                                    'agency.android.client.node.Compatibility*', 'agency.android.client.node.Contracts*', 'agency.android.client.node.Inner*',
                                    'agency.android.client.node.Rules*'])

    def test_a_class_behind_an_annotation_with_a_bracket_in_its_argument_is_given_to_pit(self) -> None:
        # Red's probe of #4483: the annotation's argument holds a `)`, and the class after it was not read, so its added line had no mutant while another mutant of the file hid that.
        path = 'android/client/src/main/kotlin/agency/android/client/zz/Probe.kt'
        text = 'package agency.android.client.zz\n\nfun probeTop(x: Int): Boolean = x > 1\n\n@Deprecated("use probeTop() instead") class Hidden {\n    fun decide(x: Int): Boolean = x > 2\n}\n'
        with Repository({path: text}):
            self.assertIn('agency.android.client.zz.Hidden*', mk.classes(diff_for(path, 6, 1)).split(','))
        # PIT given `Hidden*` and coming back with no mutant of the file is named; a report with only the mutant of the file's other class would be a judged file.
        code, out = blocking_report({path: text}, diff_for(path, 6, 1), report())
        self.assertEqual(code, 1)
        self.assertIn(f'- `{path}`', out)

    def test_every_declared_name_is_given_and_a_name_that_is_no_declaration_does_no_harm(self) -> None:
        path = 'android/client/src/main/kotlin/agency/android/client/node/Compatibility.kt'
        text = 'package agency.android.client.node\n\n// class Old\nclass About {\n    class Inner\n    object Nested\n}\n\nval a = object : Runnable { override fun run() {} }\n'
        with Repository({path: text}):
            self.assertEqual(mk.classes(diff_for(path, 4, 1)).split(','), ['agency.android.client.node.About*', 'agency.android.client.node.Compatibility*',
                                                                              'agency.android.client.node.Inner*', 'agency.android.client.node.Nested*',
                                                                              'agency.android.client.node.Old*'])

    def test_a_name_that_starts_lower_case_or_is_written_in_backticks_is_given_to_pit(self) -> None:
        path = 'android/client/src/main/kotlin/agency/android/client/zz/Odd.kt'
        text = 'package agency.android.client.zz\n\nclass lowerCase\n\nobject `Spaced Name`\n\ninterface `x`\n'
        with Repository({path: text}):
            self.assertEqual(mk.classes(diff_for(path, 3, 1)).split(','), ['agency.android.client.zz.Odd*', 'agency.android.client.zz.Spaced Name*',
                                                                             'agency.android.client.zz.lowerCase*', 'agency.android.client.zz.x*'])

    def test_a_backtick_word_that_is_no_valid_class_name_is_not_given_to_pit(self) -> None:
        # A comma splits a pattern, `*` and `?` are wildcards (one pattern can match the whole module), and the JVM allows none of `. ; [ ] / < > : \` in a class name.
        path = 'android/client/src/main/kotlin/agency/android/client/zz/Words.kt'
        words = ['a,b', '*', 'a*', 'a?b', 'a.b', 'a;b', 'a[b', 'a]b', 'a/b', 'a<b', 'a>b', 'a:b', 'a\\b']
        text = 'package agency.android.client.zz\n\n' + ''.join(f'// the class `{word}` and object `{word}`\n// class `{word}`\n' for word in words) + 'class Kept\n\nobject `Spaced Name`\n'
        text += ''.join(f'class `{word}`\n' for word in words)
        with Repository({path: text}):
            self.assertEqual(mk.classes(diff_for(path, 3, 1)).split(','), ['agency.android.client.zz.Kept*', 'agency.android.client.zz.Spaced Name*', 'agency.android.client.zz.Words*'])

    def test_a_name_with_each_character_the_jvm_allows_but_a_pattern_does_not_read_is_still_given(self) -> None:
        for name in ('Spaced Name', 'a-b', 'a$b', 'é', '日本語', 'a(b)', 'a!b'):
            self.assertTrue(mk.is_class_name(name), name)
        for name in ('a,b', 'a*', '?', 'a.b', 'a;b', 'a[b', 'a]b', 'a/b', 'a<b', 'a>b', 'a:b', 'a\\b'):
            self.assertFalse(mk.is_class_name(name), name)

    def test_every_jvm_module_of_the_android_build_is_listed(self) -> None:
        settings = (ROOT / 'android' / 'settings.gradle.kts').read_text()
        included = re.findall(r'":([\w-]+)"', settings[settings.index('include('):])
        jvm = {f'android/{name}': f':{name}' for name in included if 'org.jetbrains.kotlin.jvm' in (ROOT / 'android' / name / 'build.gradle.kts').read_text()}
        self.assertEqual(mk.JVM_MODULES, jvm)
        pick = (ROOT / 'scripts' / 'ci' / 'pick-checks.py').read_text()
        for module in mk.JVM_MODULES:
            self.assertIn('info.solidsoft.pitest', (ROOT / module / 'build.gradle.kts').read_text(), f'{module} has PIT to run')
            self.assertIn(f"(('{module}/{mk.SOURCES}**',), ('mutation-kotlin',),", pick, f'a change to the sources of {module} runs its mutants')


class TheReport(unittest.TestCase):
    def test_a_mutant_of_a_file_that_is_not_a_changed_source_is_not_read(self) -> None:
        with Repository():
            self.assertEqual(mk.read_mutants(report(mutation(9, 'SURVIVED', 'X', 'x', source='Other.kt'))), [])

    def test_only_the_mutants_of_the_added_lines_are_judged(self) -> None:
        xml = report(mutation(9, 'SURVIVED', 'ConditionalsBoundaryMutator', 'changed conditional boundary'), mutation(17, 'KILLED', 'NullReturnValsMutator', 'x'))
        self.assertEqual(judged(xml, diff_for(SOURCE, 9, 1)), ([(9, 'SURVIVED', 'ConditionalsBoundaryMutator')], 0))

    def test_the_dispatch_of_a_when_on_its_subject_is_left_out_and_a_branch_condition_is_judged(self) -> None:
        xml = report(mutation(3, 'SURVIVED', 'NegateConditionalsMutator', 'negated conditional'), mutation(3, 'NO_COVERAGE', 'RemoveConditionalMutator_EQUAL_ELSE', 'x'),
                     mutation(8, 'SURVIVED', 'NegateConditionalsMutator', 'negated conditional'), mutation(9, 'SURVIVED', 'ConditionalsBoundaryMutator', 'b'))
        self.assertEqual(judged(xml), ([(9, 'SURVIVED', 'ConditionalsBoundaryMutator')], 3))

    def test_a_boundary_of_an_inlined_library_comparison_is_left_out_and_another_mutant_of_its_line_is_not(self) -> None:
        xml = report(mutation(14, 'SURVIVED', 'ConditionalsBoundaryMutator', 'changed conditional boundary'), mutation(14, 'SURVIVED', 'VoidMethodCallMutator', 'removed call'))
        self.assertEqual(judged(xml), ([(14, 'SURVIVED', 'VoidMethodCallMutator')], 1))

    def test_a_line_below_a_skip_comment_with_a_reason_is_not_judged_and_one_with_no_reason_is(self) -> None:
        xml = report(mutation(16, 'SURVIVED', 'VoidMethodCallMutator', 'removed call to println'))
        self.assertEqual(judged(xml), ([], 0))
        with Repository({SOURCE: TEXT.replace('skip next line: only a log line', 'skip next line:')}):
            kept, _ = mk.judged(mk.read_mutants(xml), diff_for(SOURCE, 1, 18))
        self.assertEqual([m.line for m in kept], [16])

    def test_the_summary_counts_each_kind_and_names_each_survivor_and_each_line_no_test_runs(self) -> None:
        kept = [mk.Mutant(SOURCE, 9, 'SURVIVED', 'ConditionalsBoundaryMutator', 'changed conditional boundary'),
                mk.Mutant(SOURCE, 9, 'KILLED', 'NegateConditionalsMutator', 'n'), mk.Mutant(SOURCE, 10, 'TIMED_OUT', 'X', 't'),
                mk.Mutant(SOURCE, 17, 'NO_COVERAGE', 'NullReturnValsMutator', 'replaced return value with null'), mk.Mutant(SOURCE, 17, 'RUN_ERROR', 'X', 'e')]
        text = mk.summary(kept, 2)
        self.assertIn('5 mutants (2 caught, 1 survived, 1 on a line no test runs, 1 that did not run); 2 of code the compiler writes left out.', text)
        self.assertIn(f'- `{SOURCE}:9`: changed conditional boundary', text.split('**Survived**')[1].split('**On a line')[0])
        self.assertIn(f'- `{SOURCE}:17`: replaced return value with null', text.split('**On a line no test runs:**')[1])

    def test_each_mutant_that_did_not_run_is_named_with_its_status(self) -> None:
        kept = [mk.Mutant(SOURCE, 9, 'RUN_ERROR', 'ConditionalsBoundaryMutator', 'changed conditional boundary'), mk.Mutant(SOURCE, 10, 'NON_VIABLE', 'X', 'x'),
                mk.Mutant(SOURCE, 11, 'KILLED', 'X', 'k')]
        text = mk.summary(kept, 0)
        self.assertIn('3 mutants (1 caught, 0 survived, 0 on a line no test runs, 2 that did not run)', text)
        named = text.split('**Did not run**')[1]
        self.assertIn(f'- `{SOURCE}:9`: changed conditional boundary (RUN_ERROR)', named)
        self.assertIn(f'- `{SOURCE}:10`: x (NON_VIABLE)', named)
        self.assertNotIn(':11`', named)

    def test_a_run_with_nothing_to_name_says_so_in_one_line(self) -> None:
        self.assertNotIn('**', mk.summary([], 0))


class TheCommand(unittest.TestCase):
    def run_report(self, xml: str, blocking: str | None, diff: str | None = None) -> tuple[int, str]:
        with Repository() as repository:
            (repository.root / 'change.diff').write_text(diff if diff is not None else diff_for(SOURCE, 9, 1))
            (repository.root / 'mutations.xml').write_text(xml)
            env = {key: value for key, value in os.environ.items() if key != 'MUTANTS_BLOCKING'}
            if blocking is not None:
                env['MUTANTS_BLOCKING'] = blocking
            out = io.StringIO()
            with mock.patch.dict(os.environ, env, clear=True), contextlib.redirect_stdout(out):
                code = mk.main(['mutants_kotlin.py', 'report', str(repository.root / 'change.diff'), str(repository.root / 'mutations.xml')])
        return code, out.getvalue()

    def test_a_survivor_is_reported_and_fails_the_command_only_when_blocking_is_asked(self) -> None:
        xml = report(mutation(9, 'SURVIVED', 'ConditionalsBoundaryMutator', 'changed conditional boundary'))
        self.assertEqual(self.run_report(xml, None)[0], 0)
        self.assertEqual(self.run_report(xml, '0')[0], 0)
        code, text = self.run_report(xml, '1')
        self.assertEqual(code, 1)
        self.assertIn(':9`: changed conditional boundary', text)

    def test_a_caught_mutant_passes_with_blocking_too(self) -> None:
        self.assertEqual(self.run_report(report(mutation(9, 'KILLED', 'ConditionalsBoundaryMutator', 'b')), '1')[0], 0)

    def test_a_mutant_that_did_not_run_is_named_and_fails_the_command_only_when_blocking_is_asked(self) -> None:
        # What a crashed minion leaves: every mutant of the added line is RUN_ERROR, and nothing survived.
        xml = report(*(mutation(9, 'RUN_ERROR', 'ConditionalsBoundaryMutator', f'changed conditional boundary {n}') for n in range(3)))
        self.assertEqual(self.run_report(xml, None)[0], 0)
        self.assertEqual(self.run_report(xml, '0')[0], 0)
        code, text = self.run_report(xml, '1')
        self.assertEqual(code, 1)
        self.assertIn('3 that did not run', text)
        self.assertEqual(text.count('(RUN_ERROR)'), 3)

    def test_one_mutant_that_did_not_run_among_caught_ones_fails_the_command_when_blocking(self) -> None:
        xml = report(mutation(9, 'KILLED', 'ConditionalsBoundaryMutator', 'a'), mutation(9, 'NON_VIABLE', 'NegateConditionalsMutator', 'b'))
        self.assertEqual(self.run_report(xml, '1')[0], 1)

    def test_a_mutant_on_a_line_no_test_runs_fails_the_command_only_when_blocking_is_asked(self) -> None:
        # What Red's probe of #4483 came to: the added line of a class no test names, three mutants, none of them caught.
        xml = report(mutation(9, 'KILLED', 'ConditionalsBoundaryMutator', 'a'), mutation(9, 'NO_COVERAGE', 'NegateConditionalsMutator', 'b'))
        self.assertEqual(self.run_report(xml, None)[0], 0)
        self.assertEqual(self.run_report(xml, '0')[0], 0)
        code, text = self.run_report(xml, '1')
        self.assertEqual(code, 1)
        self.assertIn('1 on a line no test runs', text)

    def test_a_mutant_on_a_line_no_test_runs_that_the_change_did_not_add_or_that_a_skip_comment_leaves_out_does_not_fail_the_command(self) -> None:
        xml = report(mutation(9, 'KILLED', 'ConditionalsBoundaryMutator', 'a'), mutation(12, 'NO_COVERAGE', 'NegateConditionalsMutator', 'b'), mutation(16, 'NO_COVERAGE', 'VoidMethodCallMutator', 'c'))
        self.assertEqual(self.run_report(xml, '1')[0], 0)

    def test_a_mutant_that_did_not_run_on_a_line_the_change_did_not_add_does_not_fail_the_command(self) -> None:
        xml = report(mutation(9, 'KILLED', 'ConditionalsBoundaryMutator', 'a'), mutation(12, 'RUN_ERROR', 'NegateConditionalsMutator', 'b'))
        self.assertEqual(self.run_report(xml, '1')[0], 0)

    def test_a_report_with_no_mutant_for_the_classes_given_is_named_and_fails_the_command_only_when_blocking_is_asked(self) -> None:
        self.assertEqual(self.run_report(report(), None)[0], 0)
        self.assertEqual(self.run_report(report(), '0')[0], 0)
        code, text = self.run_report(report(), '1')
        self.assertEqual(code, 1)
        self.assertIn('**No mutant came back**', text)
        self.assertIn(f'- `{SOURCE}`', text)

    def test_a_changed_file_with_code_and_no_mutant_is_named_and_blocks_while_another_file_has_one(self) -> None:
        # What a class not named after its file looked like: PIT was not given it, and the mutant of the other changed file hid that.
        other = 'android/client/src/main/kotlin/agency/android/client/node/Compat.kt'
        files = {SOURCE: TEXT, other: 'package agency.android.client.node\n\nclass About {\n    fun check(api: Int) {\n        require(api >= 1)\n    }\n}\n'}
        diff = diff_for(SOURCE, 9, 1) + diff_for(other, 5, 1)
        xml = report(mutation(9, 'KILLED', 'ConditionalsBoundaryMutator', 'a'))
        code, out = blocking_report(files, diff, xml)
        self.assertEqual(code, 1)
        self.assertIn(f'- `{other}`', out)
        self.assertNotIn(f'- `{SOURCE}`', out)

    def test_a_changed_file_that_cannot_be_read_counts_as_having_code(self) -> None:
        with Repository({}):
            self.assertEqual(mk.files_without_mutants(diff_for(SOURCE, 9, 1), []), [SOURCE])

    def test_added_lines_that_are_no_code_need_no_mutant(self) -> None:
        # A comment, an import and a bracket, in a file that has no mutant at all.
        source = 'android/client/src/main/kotlin/agency/android/client/outcomes/Words.kt'
        text = 'package agency.android.client.outcomes\n\nimport kotlin.math.max\n// a note\n@Serializable\nclass Words(\n)\n'
        with Repository({source: text}):
            for line in (3, 4, 5, 7):
                self.assertEqual(mk.files_without_mutants(diff_for(source, line, 1), []), [], line)
            self.assertEqual(mk.files_without_mutants(diff_for(source, 6, 1), []), [source])

    def test_a_line_that_starts_with_a_spread_or_a_comment_before_code_is_code(self) -> None:
        # Red's probe of #4483: `*checks,` is a spread, and `/* x */ val y = 1` is code after a comment; neither is a line of a comment.
        source = 'android/client/src/main/kotlin/agency/android/client/zz/Spread.kt'
        text = ('package agency.android.client.zz\n\nclass Spread(private val checks: Array<() -> Boolean>) {\n    fun all(): Boolean = listOf(\n        *checks,\n'
                '    ).all { it() }\n    /* x */ val y = 1\n}\n')
        code, out = blocking_report({source: text}, diff_for(source, 5, 1), report())
        self.assertEqual(code, 1)
        self.assertIn(f'- `{source}`', out)
        with Repository({source: text}):
            self.assertEqual(mk.files_without_mutants(diff_for(source, 7, 1), []), [source])

    def test_a_line_with_code_between_two_block_comments_is_code(self) -> None:
        source = 'android/client/src/main/kotlin/agency/android/client/zz/Between.kt'
        text = 'package agency.android.client.zz\n\n/* a */ val y = 1 /* b */\n/* a */ /* b */\n'
        with Repository({source: text}):
            self.assertEqual(mk.files_without_mutants(diff_for(source, 3, 1), []), [source])
            self.assertEqual(mk.files_without_mutants(diff_for(source, 4, 1), []), [])

    def test_the_lines_of_a_comment_are_no_code(self) -> None:
        source = 'android/client/src/main/kotlin/agency/android/client/zz/Notes.kt'
        text = 'package agency.android.client.zz\n\n/** A note\n * on two lines\n */\n/* alone */\n/* opened\n   closed */\nval y = 1\n'
        with Repository({source: text}):
            for line in (3, 4, 5, 6, 7):
                self.assertEqual(mk.files_without_mutants(diff_for(source, line, 1), []), [], line)

    def test_the_last_line_of_a_file_with_no_final_newline_is_read(self) -> None:
        source = 'android/client/src/main/kotlin/agency/android/client/outcomes/Words.kt'
        with Repository({source: 'package agency.android.client.outcomes\n\nval LIMIT = 5'}):
            self.assertEqual(mk.files_without_mutants(diff_for(source, 3, 1), []), [source])

    def test_the_line_below_a_skip_comment_needs_no_mutant_either(self) -> None:
        source = 'android/client/src/main/kotlin/agency/android/client/outcomes/Words.kt'
        text = 'package agency.android.client.outcomes\n\n// mutants: skip next line: a constant\nval LIMIT = 5\nval OTHER = 6\n'
        with Repository({source: text}):
            self.assertEqual(mk.files_without_mutants(diff_for(source, 4, 1), []), [])
            self.assertEqual(mk.files_without_mutants(diff_for(source, 5, 1), []), [source])

    def test_no_classes_and_no_mutant_is_a_run_with_nothing_to_judge_with_blocking_too(self) -> None:
        other = 'android/client/src/test/kotlin/agency/android/client/ReaderTest.kt'
        code, text = self.run_report(report(), '1', diff_for(other, 1, 1))
        self.assertEqual(code, 0)
        self.assertNotIn('No mutant came back', text)

    def test_added_lines_that_have_no_mutant_of_their_own_do_not_fail_the_command_when_other_lines_of_the_classes_have_mutants(self) -> None:
        # The added line is a comment, or sits below a skip comment: PIT gave mutants of the rest of the file, and the lines of the change have none.
        xml = report(mutation(3, 'KILLED', 'ConditionalsBoundaryMutator', 'a'))
        self.assertEqual(self.run_report(xml, '1', diff_for(SOURCE, 18, 1))[0], 0)
        self.assertEqual(self.run_report(report(mutation(3, 'KILLED', 'X', 'a'), mutation(16, 'SURVIVED', 'X', 'skipped')), '1', diff_for(SOURCE, 15, 2))[0], 0)

    def test_the_classes_command_prints_the_patterns(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            (Path(folder) / 'change.diff').write_text(diff_for(SOURCE, 1, 1))
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                self.assertEqual(mk.main(['mutants_kotlin.py', 'classes', str(Path(folder) / 'change.diff')]), 0)
        self.assertEqual(out.getvalue().strip(), 'agency.android.client.outcomes.Reader*')

    def test_a_command_it_does_not_know_or_with_other_arguments_is_refused_with_the_usage(self) -> None:
        for argv in (['other'], ['other', 'a'], ['classes'], ['classes', 'a', 'b'], ['report', 'a'], ['report', 'a', 'b', 'c']):
            with self.subTest(argv):
                error = io.StringIO()
                with contextlib.redirect_stderr(error):
                    self.assertEqual(mk.main(['mutants_kotlin.py', *argv]), 2)
                self.assertIn('mutants_kotlin.py report <diff> <mutations.xml>', error.getvalue())

    def test_a_mutant_cannot_be_changed_once_read(self) -> None:
        with self.assertRaises(dataclasses.FrozenInstanceError):
            mk.Mutant(SOURCE, 1, 'KILLED', 'X', 'x').line = 2  # type: ignore[misc]

    def test_the_script_reads_the_sources_of_the_repository_it_is_in(self) -> None:
        # A file of the repository and a mutant on its first line: the script, run as the workflow runs it, finds the file and keeps the mutant.
        path = next(iter(sorted((ROOT / 'android' / 'client' / 'src' / 'main' / 'kotlin').rglob('*.kt'))))
        relative = path.relative_to(ROOT).as_posix()
        package = path.parent.relative_to(ROOT / 'android' / 'client' / 'src' / 'main' / 'kotlin').as_posix().replace('/', '.')
        with tempfile.TemporaryDirectory() as folder:
            (Path(folder) / 'change.diff').write_text(diff_for(relative, 1, 1))
            (Path(folder) / 'mutations.xml').write_text(report(mutation(1, 'SURVIVED', 'VoidMethodCallMutator', 'removed call', path.name, f'{package}.{path.stem}Kt')))
            result = subprocess.run([sys.executable, '-I', '-B', str(ROOT / 'scripts' / 'ci' / 'mutants_kotlin.py'), 'report', 'change.diff', 'mutations.xml'],
                                    cwd=folder, stdin=subprocess.DEVNULL, capture_output=True, text=True, env={'PATH': os.environ['PATH'], 'HOME': folder, 'MUTANTS_BLOCKING': '1'})
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertIn(f'- `{relative}:1`: removed call', result.stdout)


if __name__ == '__main__':
    unittest.main()
