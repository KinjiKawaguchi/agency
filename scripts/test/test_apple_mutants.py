"""scripts/ci/apple_mutants.py: which Swift files of the Apple package a change judges and by which suites, what Muter's report becomes, and the run (agency#3670)."""
from __future__ import annotations

import contextlib
import io
import json
import stat
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'scripts' / 'ci'))

import apple_mutants as AM  # noqa: E402

SRC = 'apple/AgencyKit/Sources/AgencyModel'
TESTS = 'apple/AgencyKit/Tests/AgencyModelTests'


def declared(*names: str) -> dict[str, list[str]]:
    return {f'{TESTS}/{name}Tests.swift': [f'{name}Tests'] for name in names}


def operator(path: str, line: int, outcome: str, what: str = 'changed > to <') -> dict:
    return {'mutationSnapshot': {'description': what}, 'mutationPoint': {'filePath': path, 'position': {'line': line}}, 'testSuiteOutcome': outcome}


COPY = '/work/AgencyKit_mutated/Sources/AgencyModel/Funding/WindowForecast.swift'
REPORT = {'fileReports': [
    {'fileName': 'WindowForecast.swift', 'appliedOperators': [
        operator(COPY, 41, 'failed'), operator(COPY, 55, 'passed', 'changed == to !='), operator(COPY, 56, 'buildError'), operator(COPY, 57, 'buildError'),
        operator(COPY, 58, 'timeout')]},
    {'fileName': 'NodeClient.swift', 'appliedOperators': [operator('', 0, 'noCoverage')]},
]}


class Suites(unittest.TestCase):
    def test_each_declaration_of_a_type_named_tests_is_a_suite(self) -> None:
        text = ('import Testing\n\n@Suite("x")\nstruct WindowForecastTests {\n}\n\nfinal class StoreTests: XCTestCase {}\n'
                'private enum ParseTests {}\n    public struct NestedTests {}\nclass PlainTests {}\ninternal final class OtherTests {}\n')
        self.assertEqual(AM.declared_suites(text), ['WindowForecastTests', 'StoreTests', 'ParseTests', 'NestedTests', 'PlainTests', 'OtherTests'])

    def test_a_type_whose_name_does_not_end_in_tests_is_not_a_suite(self) -> None:
        self.assertEqual(AM.declared_suites('struct Helper {}\nstruct TestsOfThat {}\nlet x = "struct FakeTests"\nextension Foo { struct InnerThings {} }\n'), [])

    def test_a_suite_declared_twice_is_named_once_in_the_order_of_the_file(self) -> None:
        self.assertEqual(AM.declared_suites('struct BTests {}\nstruct ATests {}\nstruct BTests {}\n'), ['BTests', 'ATests'])


class Plan(unittest.TestCase):
    def test_a_changed_source_is_judged_by_the_suite_that_carries_its_name(self) -> None:
        plan = AM.plan_of([f'{SRC}/Funding/WindowForecast.swift'], declared('WindowForecast', 'Other'))
        self.assertEqual(plan, AM.Plan(['Sources/AgencyModel/Funding/WindowForecast.swift'], ['WindowForecastTests'], []))

    def test_a_source_with_no_suite_of_its_name_is_not_judged_and_says_why(self) -> None:
        plan = AM.plan_of([f'{SRC}/Funding/WindowForecast.swift', f'{SRC}/Funding/Lonely.swift'], declared('WindowForecast'))
        self.assertEqual(plan.files, ['Sources/AgencyModel/Funding/WindowForecast.swift'])
        self.assertEqual(plan.not_judged, [{'file': 'Sources/AgencyModel/Funding/Lonely.swift', 'reason': 'no suite named LonelyTests, none that names a type of it, and no test file changed'}])

    def test_the_suite_must_be_declared_by_a_test_file_of_the_package(self) -> None:
        plan = AM.plan_of([f'{SRC}/Foo.swift'], {'apple/AgencyKit/Sources/AgencyModel/FooTests.swift': ['FooTests']})
        self.assertEqual(plan.files, ['Sources/AgencyModel/Foo.swift'])
        self.assertEqual(AM.plan_of([f'{SRC}/Foo.swift'], {}).files, [])

    def test_only_swift_sources_of_the_package_are_judged(self) -> None:
        changed = [f'{TESTS}/FooTests.swift', 'apple/App/Foo.swift', f'{SRC}/Foo.m', 'web/src/Foo.swift', 'apple/AgencyKitX/Sources/Foo.swift', 'docs/apple.md',
                   'apple/AgencyKit/Package.swift', 'x/apple/AgencyKit/Sources/Foo.swift']
        self.assertEqual(AM.plan_of(changed, declared('Foo')), AM.Plan([], ['FooTests'], []))

    def test_a_source_directly_under_sources_is_judged(self) -> None:
        self.assertEqual(AM.plan_of(['apple/AgencyKit/Sources/Foo.swift'], declared('Foo')).files, ['Sources/Foo.swift'])

    def test_a_source_with_no_suite_of_its_name_is_judged_by_the_suites_of_the_test_files_the_change_touches(self) -> None:
        declared_by_file = {**declared('Foo'), f'{TESTS}/Extra.swift': ['ExtraTests']}
        plan = AM.plan_of([f'{SRC}/Lonely.swift', f'{SRC}/Foo.swift', f'{TESTS}/Extra.swift'], declared_by_file)
        self.assertEqual(plan, AM.Plan(['Sources/AgencyModel/Foo.swift', 'Sources/AgencyModel/Lonely.swift'], ['ExtraTests', 'FooTests'], []))

    def test_a_changed_test_file_that_declares_no_suite_leaves_a_source_with_no_suite_not_judged(self) -> None:
        plan = AM.plan_of([f'{SRC}/Lonely.swift', f'{TESTS}/Helper.swift'], {f'{TESTS}/Helper.swift': []})
        self.assertEqual(plan, AM.Plan([], [], [{'file': 'Sources/AgencyModel/Lonely.swift', 'reason': 'no suite named LonelyTests, none that names a type of it, and no test file changed'}]))

    def test_the_cap_applies_to_a_source_judged_by_the_touched_suites(self) -> None:
        names = [f'F{index:02d}' for index in range(AM.MAX_FILES + 1)]
        plan = AM.plan_of([f'{SRC}/{name}.swift' for name in names] + [f'{TESTS}/Extra.swift'], {f'{TESTS}/Extra.swift': ['ExtraTests']})
        self.assertEqual(len(plan.files), AM.MAX_FILES)
        self.assertEqual(plan.not_judged, [{'file': f'Sources/AgencyModel/{names[-1]}.swift', 'reason': f'over the {AM.MAX_FILES} files a run judges'}])
        self.assertEqual(plan.suites, ['ExtraTests'])

    def test_the_suites_a_changed_test_file_declares_are_added(self) -> None:
        declared_by_file = {**declared('Foo'), f'{TESTS}/Extra.swift': ['ExtraTests', 'MoreTests'], f'{TESTS}/Unchanged.swift': ['UnchangedTests']}
        plan = AM.plan_of([f'{SRC}/Foo.swift', f'{TESTS}/Extra.swift'], declared_by_file)
        self.assertEqual(plan.suites, ['ExtraTests', 'FooTests', 'MoreTests'])

    def test_a_changed_test_file_the_package_does_not_hold_adds_nothing(self) -> None:
        self.assertEqual(AM.plan_of([f'{TESTS}/Gone.swift'], {}), AM.Plan([], [], []))

    def test_the_files_are_taken_in_order_and_the_ones_over_the_cap_are_named(self) -> None:
        names = [f'F{index:02d}' for index in range(AM.MAX_FILES + 2)]
        plan = AM.plan_of([f'{SRC}/{name}.swift' for name in reversed(names)], declared(*names))
        self.assertEqual(plan.files, [f'Sources/AgencyModel/{name}.swift' for name in names[:AM.MAX_FILES]])
        self.assertEqual([one['file'] for one in plan.not_judged], [f'Sources/AgencyModel/{name}.swift' for name in names[AM.MAX_FILES:]])
        self.assertEqual({one['reason'] for one in plan.not_judged}, {f'over the {AM.MAX_FILES} files a run judges'})
        self.assertEqual(plan.suites, sorted(f'{name}Tests' for name in names[:AM.MAX_FILES]))

    def test_exactly_the_cap_is_judged_whole(self) -> None:
        names = [f'F{index:02d}' for index in range(AM.MAX_FILES)]
        plan = AM.plan_of([f'{SRC}/{name}.swift' for name in names], declared(*names))
        self.assertEqual((len(plan.files), plan.not_judged), (AM.MAX_FILES, []))


STORE = 'public final class DevicesStore {\n}\nextension DevicesStore { func more() {} }\nprivate struct NoDevices {}\n'
STORE_TESTS = '@Suite("a")\nstruct DevicesStoreTests {\n  let x = DevicesStore()\n}\n'
HELD_TESTS = '@Suite("b")\nstruct DevicesHeldTests {\n  let x = DevicesStore(source: s)\n}\n\n@Suite("c")\nstruct UnrelatedTests {\n  let y = DevicesStoreX()\n}\n'


class Exercising(unittest.TestCase):
    def test_the_types_a_source_declares_or_extends_are_read_in_order_once_each(self) -> None:
        self.assertEqual(AM.declared_types(STORE), ['DevicesStore', 'NoDevices'])
        self.assertEqual(AM.declared_types('extension Other { }\nstruct Mine {}\n'), ['Mine'], 'a type that is only extended is not named when the file declares others')
        self.assertEqual(AM.declared_types('extension DeviceChangeSender { }\nextension DeviceChangeSender { }\n'), ['DeviceChangeSender'], 'a file of extensions is named by what it extends')
        self.assertEqual(AM.declared_types('enum A {}\n  actor B {}\nprotocol C {}\nlet x = "struct Fake {}"\n'), ['A', 'B', 'C'])

    def test_a_suite_that_names_a_type_of_the_source_exercises_it_and_another_in_the_same_file_does_not(self) -> None:
        tests = {f'{TESTS}/DevicesTests.swift': STORE_TESTS, f'{TESTS}/HeldTests.swift': HELD_TESTS}
        self.assertEqual(AM.suites_exercising(STORE, tests), ['DevicesStoreTests', 'DevicesHeldTests'])

    def test_a_type_is_named_as_a_whole_word(self) -> None:
        self.assertEqual(AM.suites_exercising(STORE, {f'{TESTS}/X.swift': 'struct XTests {\n  let y = DevicesStoreX()\n  let z = MyDevicesStore()\n}\n'}), [])

    def test_a_source_that_declares_no_type_is_exercised_by_none(self) -> None:
        self.assertEqual(AM.suites_exercising('let x = 1\n', {f'{TESTS}/X.swift': STORE_TESTS}), [])

    def test_a_helper_between_two_suites_belongs_to_the_one_before_it(self) -> None:
        text = 'struct ATests {}\nprivate final class Fake { let s = DevicesStore() }\nstruct BTests {}\n'
        self.assertEqual(AM.suites_exercising(STORE, {f'{TESTS}/X.swift': text}), ['ATests'])

    def test_a_suite_does_not_take_the_mention_of_a_later_one(self) -> None:
        text = 'struct ATests {}\nstruct BTests {}\nstruct CTests { let s = DevicesStore() }\nstruct DTests {}\n'
        self.assertEqual(AM.suites_exercising(STORE, {f'{TESTS}/X.swift': text}), ['CTests'])

    def test_the_one_before_the_last_suite_does_not_take_the_mention_of_the_last(self) -> None:
        text = 'struct ATests {}\nstruct BTests { let s = DevicesStore() }\n'
        self.assertEqual(AM.suites_exercising(STORE, {f'{TESTS}/X.swift': text}), ['BTests'])

    def test_no_more_than_the_cap_is_kept(self) -> None:
        text = ''.join(f'struct S{index:02d}Tests {{ let s = DevicesStore() }}\n' for index in range(AM.MAX_SUITES + 5))
        self.assertEqual(len(AM.suites_exercising(STORE, {f'{TESTS}/X.swift': text})), AM.MAX_SUITES)

    def test_a_source_is_judged_by_the_suites_that_exercise_it_besides_the_one_of_its_name(self) -> None:
        plan = AM.plan_of([f'{SRC}/Devices/DevicesStore.swift'], declared('DevicesStore'), {'Sources/AgencyModel/Devices/DevicesStore.swift': ['DevicesHeldTests', 'DevicesStoreTests']})
        self.assertEqual(plan.suites, ['DevicesHeldTests', 'DevicesStoreTests'])

    def test_a_cut_back_to_the_suite_of_the_name_would_miss_the_suites_that_exercise_the_source(self) -> None:
        # What the plan was before the suites were derived from the code: with no `exercising`, only the suite of the name judges the file.
        cut = AM.plan_of([f'{SRC}/Devices/DevicesStore.swift'], declared('DevicesStore'))
        full = AM.plan_of([f'{SRC}/Devices/DevicesStore.swift'], declared('DevicesStore'), {'Sources/AgencyModel/Devices/DevicesStore.swift': ['DevicesHeldTests']})
        self.assertEqual(cut.suites, ['DevicesStoreTests'])
        self.assertIn('DevicesHeldTests', full.suites)

    def test_a_source_with_no_suite_of_its_name_is_judged_when_another_suite_exercises_it(self) -> None:
        plan = AM.plan_of([f'{SRC}/Lonely.swift'], {}, {'Sources/AgencyModel/Lonely.swift': ['OtherTests']})
        self.assertEqual(plan, AM.Plan(['Sources/AgencyModel/Lonely.swift'], ['OtherTests'], []))


class Report(unittest.TestCase):
    def test_the_counts_and_the_survivors_of_a_report(self) -> None:
        self.assertEqual(AM.summarize(REPORT), {
            'mutants': 5, 'caught': 1, 'survived': 1, 'otherOutcomes': {'buildError': 2, 'timeout': 1},
            'survivors': [{'file': 'Sources/AgencyModel/Funding/WindowForecast.swift', 'line': 55, 'mutant': 'changed == to !='}]})

    def test_an_entry_with_no_file_path_is_no_mutant(self) -> None:
        counts = AM.summarize({'fileReports': [{'appliedOperators': [operator('', 0, 'noCoverage'), operator('', 0, 'passed')]}]})
        self.assertEqual((counts['mutants'], counts['survived'], counts['otherOutcomes']), (0, 0, {}))

    def test_an_empty_report_has_no_mutants(self) -> None:
        self.assertEqual(AM.summarize({}), {'mutants': 0, 'caught': 0, 'survived': 0, 'otherOutcomes': {}, 'survivors': []})
        self.assertEqual(AM.summarize({'fileReports': [{'fileName': 'A.swift'}]})['mutants'], 0)

    def test_a_path_is_cut_at_the_first_copy_directory(self) -> None:
        self.assertEqual(AM.source_of('/a_mutated/Sources/b_mutated/C.swift'), 'Sources/b_mutated/C.swift')

    def test_a_path_is_given_in_the_package_and_one_without_the_copy_is_left_as_it_is(self) -> None:
        self.assertEqual(AM.source_of('/a/b/AgencyKit_mutated/Sources/X/Y.swift'), 'Sources/X/Y.swift')
        self.assertEqual(AM.source_of('Sources/X/Y.swift'), 'Sources/X/Y.swift')


ONE = {'fileReports': [{'fileName': 'B.swift', 'appliedOperators': [operator('/w/AgencyKit_mutated/Sources/B.swift', 7, 'failed'), operator('/w/AgencyKit_mutated/Sources/B.swift', 9, 'passed', 'changed < to >')]}]}


class Combined(unittest.TestCase):
    def test_the_counts_and_survivors_of_reports_are_added(self) -> None:
        first, second = AM.summarize(REPORT), AM.summarize(ONE)
        both = AM.combine([first, second])
        self.assertEqual((both['mutants'], both['caught'], both['survived']), (7, 2, 2))
        self.assertEqual(both['otherOutcomes'], {'buildError': 2, 'timeout': 1})
        self.assertEqual([one['line'] for one in both['survivors']], [55, 9])

    def test_the_other_outcomes_of_reports_are_added_by_name(self) -> None:
        one = {'mutants': 2, 'caught': 0, 'survived': 0, 'otherOutcomes': {'buildError': 2}, 'survivors': []}
        two = {'mutants': 3, 'caught': 0, 'survived': 0, 'otherOutcomes': {'buildError': 1, 'timeout': 2}, 'survivors': []}
        self.assertEqual(AM.combine([one, two])['otherOutcomes'], {'buildError': 3, 'timeout': 2})

    def test_no_report_is_no_mutant(self) -> None:
        self.assertEqual(AM.combine([]), {'mutants': 0, 'caught': 0, 'survived': 0, 'otherOutcomes': {}, 'survivors': []})


class Result(unittest.TestCase):
    PLAN = AM.Plan(['Sources/A.swift', 'Sources/B.swift'], ['ATests', 'BTests'], [{'file': 'Sources/C.swift', 'reason': 'no suite named CTests'}])

    def test_a_run_that_ended_names_its_files_and_counts(self) -> None:
        result = AM.result_of(self.PLAN, {'Sources/A.swift': REPORT, 'Sources/B.swift': ONE}, [], 150, False, None)
        self.assertEqual(result['judged'], ['Sources/A.swift', 'Sources/B.swift'])
        self.assertEqual(result['suites'], ['ATests', 'BTests'])
        self.assertEqual(result['notJudged'], [{'file': 'Sources/C.swift', 'reason': 'no suite named CTests'}])
        self.assertEqual((result['mutants'], result['caught'], result['survived'], result['seconds'], result['limitReached'], result['error']), (7, 2, 2, 150, False, None))
        self.assertEqual([one['line'] for one in result['survivors']], [55, 9])

    def test_a_run_that_hit_the_limit_keeps_the_verdict_of_each_file_that_ended_and_names_the_others(self) -> None:
        later = [{'file': 'Sources/B.swift', 'reason': 'the time limit was reached'}]
        result = AM.result_of(self.PLAN, {'Sources/A.swift': REPORT}, later, 900, True, 'the time limit was reached')
        self.assertEqual(result['judged'], ['Sources/A.swift'])
        self.assertEqual(result['notJudged'], [{'file': 'Sources/C.swift', 'reason': 'no suite named CTests'}, *later])
        self.assertEqual((result['mutants'], result['caught'], result['survived'], result['limitReached']), (5, 1, 1, True))

    def test_a_run_that_ended_no_file_has_no_counts(self) -> None:
        result = AM.result_of(self.PLAN, {}, [{'file': 'Sources/A.swift', 'reason': 'the time limit was reached'}, {'file': 'Sources/B.swift', 'reason': 'the time limit was reached'}], 900, True, 'x')
        self.assertEqual(result['judged'], [])
        self.assertEqual((result['mutants'], result['caught'], result['survived'], result['otherOutcomes'], result['survivors']), (0, 0, 0, {}, []))

    def test_the_judged_files_are_in_the_order_of_the_plan(self) -> None:
        result = AM.result_of(self.PLAN, {'Sources/B.swift': ONE, 'Sources/A.swift': REPORT}, [], 1, False, None)
        self.assertEqual(result['judged'], ['Sources/A.swift', 'Sources/B.swift'])

    def test_a_run_with_no_report_that_did_not_hit_the_limit_does_not_name_the_limit(self) -> None:
        result = AM.result_of(self.PLAN, {}, [{'file': 'Sources/A.swift', 'reason': 'Muter exited with 3 and wrote no report'}], 12, False, 'Muter exited with 3 and wrote no report')
        self.assertEqual(result['judged'], [])
        self.assertEqual([one['file'] for one in result['notJudged']], ['Sources/C.swift', 'Sources/A.swift'])
        self.assertEqual((result['limitReached'], result['error']), (False, 'Muter exited with 3 and wrote no report'))

    def test_the_input_plan_is_not_changed(self) -> None:
        AM.result_of(self.PLAN, {}, [{'file': 'Sources/A.swift', 'reason': 'x'}], 1, True, 'x')
        self.assertEqual(len(self.PLAN.not_judged), 1)


class Summary(unittest.TestCase):
    def test_the_summary_says_the_counts_the_survivors_and_what_was_left_out(self) -> None:
        text = AM.render(AM.result_of(Result.PLAN, {'Sources/A.swift': REPORT, 'Sources/B.swift': {}}, [], 150, False, None))
        self.assertIn('2 files judged by `ATests|BTests`: 5 mutants, 1 caught, 1 survived, 2 buildError, 1 timeout, in 150 s.', text)
        self.assertIn('Mutants no test caught:', text)
        self.assertIn('- `Sources/AgencyModel/Funding/WindowForecast.swift:55` changed == to !=', text)
        self.assertIn('Not judged:', text)
        self.assertIn('- `Sources/C.swift`: no suite named CTests', text)
        self.assertNotIn('did not end', text)
        self.assertIn('does not change a constant or the edge of a range', text)

    def test_a_run_with_no_survivor_and_nothing_left_out_has_neither_list(self) -> None:
        result = AM.result_of(AM.Plan(['Sources/A.swift'], ['ATests'], []), {'Sources/A.swift': {'fileReports': [{'appliedOperators': [operator(COPY, 1, 'failed')]}]}}, [], 9, False, None)
        text = AM.render(result)
        self.assertIn('1 files judged by `ATests`: 1 mutants, 1 caught, 0 survived, in 9 s.', text)
        self.assertNotIn('Mutants no test caught', text)
        self.assertNotIn('Not judged', text)

    def test_a_run_that_did_not_end_says_so_and_has_no_counts_line_when_no_file_ended(self) -> None:
        text = AM.render(AM.result_of(Result.PLAN, {}, [{'file': 'Sources/A.swift', 'reason': 'the time limit was reached'}], 900, True, 'the time limit was reached'))
        self.assertIn('The run did not end: the time limit was reached', text)
        self.assertNotIn('files judged by', text)
        self.assertIn('- `Sources/A.swift`: the time limit was reached', text)

    def test_a_run_that_hit_the_limit_says_the_verdicts_of_the_files_that_ended_and_names_the_others(self) -> None:
        later = [{'file': 'Sources/B.swift', 'reason': 'the time limit was reached'}]
        text = AM.render(AM.result_of(Result.PLAN, {'Sources/A.swift': REPORT}, later, 900, True, 'the time limit was reached'))
        self.assertIn('The run did not end: the time limit was reached', text)
        self.assertIn('1 files judged by `ATests|BTests`: 5 mutants, 1 caught, 1 survived', text)
        self.assertIn('- `Sources/AgencyModel/Funding/WindowForecast.swift:55` changed == to !=', text)
        self.assertIn('- `Sources/B.swift`: the time limit was reached', text)


VIEWS = """struct Screen {
    /// A row.
    @ViewBuilder
    private func row(_ count: Int) -> some View {
        let closing = "}"
        let counted = "\\(["}"].count)"
        Text("\\(["}"].count)" + closing + "\\(count > 1 ? "{" : "}")") // }
    }

    var body: some View {
        VStack { row(1) }
    }

    var total: Int { 3 }
    func plain() -> Int { 1 }
    let kept: some View = Text("x")
}
"""


class Views(unittest.TestCase):
    """A function or a computed property that returns `some View` is fenced from Muter, which cannot build a mutant of one: that is what ended a run with exit 255 (agency#3794)."""

    def test_views_next_to_each_other_share_one_fence_with_their_attributes(self) -> None:
        text, count = AM.fence_views(VIEWS)
        self.assertEqual(count, 2)
        self.assertEqual((text.count('// muter:disable'), text.count('// muter:enable')), (1, 1))
        lines = text.split('\n')
        self.assertEqual(lines[lines.index('    @ViewBuilder') - 1], '    // muter:disable')
        self.assertIn('    var body: some View {\n        VStack { row(1) }\n    }\n    // muter:enable\n\n    var total: Int { 3 }', text)
        self.assertIn('    // muter:enable\n\n    var total: Int { 3 }\n    func plain() -> Int { 1 }\n    let kept: some View = Text("x")\n}', text)

    def test_views_with_code_between_them_have_a_fence_each(self) -> None:
        source = 'struct A {\n    var a: some View { Text("a") }\n    func plain() -> Int { 1 }\n    var b: some View { Text("b") }\n}\n'
        text, count = AM.fence_views(source)
        self.assertEqual(count, 2)
        self.assertEqual(text, 'struct A {\n    // muter:disable\n    var a: some View { Text("a") }\n    // muter:enable\n    func plain() -> Int { 1 }\n'
                               '    // muter:disable\n    var b: some View { Text("b") }\n    // muter:enable\n}\n')

    def test_a_comment_between_two_views_does_not_part_their_fence(self) -> None:
        source = 'struct A {\n    var a: some View { Text("a") }\n\n    /// The other.\n    var b: some View { Text("b") }\n}\n'
        text, _ = AM.fence_views(source)
        self.assertEqual((text.count('// muter:disable'), text.count('// muter:enable')), (1, 1))

    def test_find_or_end_gives_the_length_of_the_text_when_there_is_none(self) -> None:
        self.assertEqual((AM.find_or_end('\nx', '\n', 0), AM.find_or_end('ab\n', '\n', 0), AM.find_or_end('ab', '\n', 0)), (0, 2, 2))

    def test_a_line_ends_after_its_newline_or_with_the_text(self) -> None:
        self.assertEqual((AM.line_end('a\nb', 0), AM.line_end('a\nb', 2), AM.line_end('a\n', 1), AM.line_end('ab', 0)), (2, 3, 2, 2))

    def test_a_string_ends_at_its_closing_quote_and_an_escape_does_not_close_it(self) -> None:
        self.assertEqual(AM.skip_string('abc', 0, '"'), 3, 'an unterminated one ends with the text')
        self.assertEqual(AM.skip_string('ab" tail', 0, '"'), 3)
        self.assertEqual(AM.skip_string('\\n" tail', 0, '"'), 3, 'an escape takes the character after it')
        self.assertEqual(AM.skip_string('\\"x" tail', 0, '"'), 4)
        self.assertEqual(AM.skip_string('a"""b', 0, '"""'), 4, 'a triple quote closes a multi-line one')

    def test_an_interpolation_in_a_string_is_code(self) -> None:
        self.assertEqual(AM.skip_string('\\()" tail', 0, '"'), 4, 'an empty one')
        self.assertEqual(AM.skip_string('\\(["}"].count)" tail', 0, '"'), 15, 'a string in it with a brace')
        self.assertEqual(AM.skip_string('\\(f(")"))" tail', 0, '"'), 10, 'a bracket in a string in it')

    def test_a_scan_stops_at_the_first_character_of_the_stop_set_outside_brackets_comments_and_strings(self) -> None:
        self.assertEqual(AM.scan('abc', 0, ')'), 3, 'none: the length of the text')
        self.assertEqual(AM.scan('a)b', 0, ')'), 1)
        self.assertEqual(AM.scan('(a)b)', 0, ')'), 4, 'a bracket opened and closed is passed over')
        self.assertEqual(AM.scan('{)}x)', 0, ')'), 4, 'a bracket of another kind opens too')
        self.assertEqual(AM.scan('x, y', 0, ',;'), 1, 'any character of the set')
        self.assertEqual(AM.scan(')))', 0, ')'), 0, 'depth never goes below nought')
        self.assertEqual(AM.scan('} )', 1, ')'), 2, 'from the index given')

    def test_a_scan_passes_over_comments_and_strings(self) -> None:
        self.assertEqual(AM.scan('// )\n)', 0, ')'), 5, 'a line comment ends at its line')
        self.assertEqual(AM.scan('// )', 0, ')'), 4, 'or with the text')
        self.assertEqual(AM.scan('/* ) */)', 0, ')'), 7, 'a block comment')
        self.assertEqual(AM.scan('/**/)', 0, ')'), 4, 'one with nothing in it')
        self.assertEqual(AM.scan('/*/ ) */ )', 0, ')'), 9, 'the slash after the star does not close it')
        self.assertEqual(AM.scan('/* )', 0, ')'), 4, 'an unterminated one ends with the text')
        self.assertEqual(AM.scan('")" )', 0, ')'), 4, 'a string')
        self.assertEqual(AM.scan('"" )', 0, ')'), 3, 'an empty one')
        self.assertEqual(AM.scan('""")""" )', 0, ')'), 8, 'a multi-line one')
        self.assertEqual(AM.scan('"""""" )', 0, ')'), 7, 'an empty multi-line one')

    def test_the_span_of_a_view_ends_after_its_closing_brace(self) -> None:
        source = 'struct A {\n    var a: some View { Text("a") }\n}\n'
        (start, end), = AM.view_spans(source)
        self.assertEqual((source[start:end], start), ('    var a: some View { Text("a") }', source.index('    var a')))
        self.assertEqual(AM.view_spans('var a: some View {}'), [(0, 19)], 'a body that ends the text')

    def test_a_view_with_an_empty_body_is_fenced_and_one_with_no_body_is_not(self) -> None:
        self.assertEqual(AM.fence_views('struct A {\n    var a: some View {}\n}\n'), ('struct A {\n    // muter:disable\n    var a: some View {}\n    // muter:enable\n}\n', 1))
        self.assertEqual(AM.fence_views('var a: some View'), ('var a: some View', 0))
        self.assertEqual(AM.fence_views('var a: some View {}'), ('// muter:disable\nvar a: some View {}// muter:enable\n', 1))

    def test_a_brace_in_a_string_or_a_comment_does_not_end_the_body(self) -> None:
        text, _ = AM.fence_views(VIEWS)
        body = text[text.index('private func row'):text.index('// muter:enable')]
        self.assertIn('Text("\\(["}"].count)" + closing + "\\(count > 1 ? "{" : "}")") // }', body)
        self.assertTrue(body.rstrip().endswith('}'))

    def test_a_source_with_no_view_is_not_changed(self) -> None:
        source = 'struct A {\n    func f() -> Int { 1 }\n    var g: Int { 2 }\n    func h(_ content: some View) -> Int { 3 }\n    var pending: some View\n    func after() -> Int { 4 }\n}\n'
        self.assertEqual(AM.fence_views(source), (source, 0))

    def test_a_view_inside_another_is_not_fenced_twice(self) -> None:
        source = 'struct A {\n    var body: some View {\n        func inner() -> some View { Text("x") }\n        return inner()\n    }\n}\n'
        text, count = AM.fence_views(source)
        self.assertEqual((count, text.count('// muter:disable')), (1, 1))

    def test_the_files_are_fenced_for_the_block_and_put_back_after_it(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            package = Path(directory)
            (package / 'Sources').mkdir()
            (package / 'Sources' / 'A.swift').write_text(VIEWS)
            (package / 'Sources' / 'B.swift').write_text('struct B {}\n')
            with AM.fenced(package, ['Sources/A.swift', 'Sources/B.swift', 'Sources/Gone.swift']) as counts:
                self.assertEqual(counts, {'Sources/A.swift': 2})
                self.assertIn('// muter:disable', (package / 'Sources' / 'A.swift').read_text())
                self.assertEqual((package / 'Sources' / 'B.swift').read_text(), 'struct B {}\n')
            self.assertEqual((package / 'Sources' / 'A.swift').read_text(), VIEWS)

    def test_the_files_are_put_back_when_the_block_fails(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / 'A.swift'
            path.write_text(VIEWS)
            with self.assertRaises(RuntimeError), AM.fenced(Path(directory), ['A.swift']):
                raise RuntimeError('muter')
            self.assertEqual(path.read_text(), VIEWS)

    def test_the_summary_names_the_views_left_out_of_each_file(self) -> None:
        result = AM.result_of(AM.Plan(['Sources/A.swift'], ['ATests'], []), {'Sources/A.swift': {'fileReports': []}}, [], 5, False, None, {'Sources/B.swift': 3, 'Sources/A.swift': 1})
        self.assertEqual(result['viewsLeftOut'], [{'file': 'Sources/A.swift', 'functions': 1}, {'file': 'Sources/B.swift', 'functions': 3}])
        self.assertIn('Left out of the mutation (a function that returns `some View`: Muter cannot build a mutant of one):\n\n- `Sources/A.swift`: 1\n- `Sources/B.swift`: 3', AM.render(result))
        self.assertNotIn('Left out of the mutation', AM.render(AM.result_of(AM.Plan(['Sources/A.swift'], ['ATests'], []), {'Sources/A.swift': {'fileReports': []}}, [], 5, False, None)))

def git(repo: Path, *args: str) -> None:
    subprocess.run(['git', '-C', str(repo), '-c', 'user.name=t', '-c', 'user.email=t@example.com', '-c', 'commit.gpgsign=false', *args], check=True, capture_output=True)


class Repository(unittest.TestCase):
    def setUp(self) -> None:
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.repo = Path(self.directory.name)
        git(self.repo, 'init', '-q', '-b', 'main')

    def write(self, name: str, text: str = 'x\n') -> None:
        path = self.repo / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)

    def commit(self, message: str) -> str:
        git(self.repo, 'add', '-A')
        git(self.repo, 'commit', '-q', '-m', message)
        return subprocess.run(['git', '-C', str(self.repo), 'rev-parse', 'HEAD'], check=True, capture_output=True, text=True).stdout.strip()


class Changes(Repository):
    def test_the_files_a_change_adds_or_modifies_are_the_changed_ones(self) -> None:
        self.write('keep.swift')
        self.write('edit.swift')
        self.write('delete.swift')
        self.write('rename-from.swift', 'one two three four five six seven\n')
        base = self.commit('base')
        self.write('edit.swift', 'changed\n')
        self.write('new.swift')
        (self.repo / 'delete.swift').unlink()
        (self.repo / 'rename-from.swift').rename(self.repo / 'rename-to.swift')
        head = self.commit('change')
        self.assertEqual(sorted(AM.git_changed(str(self.repo), base, head)), ['edit.swift', 'new.swift', 'rename-to.swift'])

    def test_the_change_is_read_from_the_merge_base(self) -> None:
        self.write('a.swift')
        base = self.commit('base')
        git(self.repo, 'checkout', '-q', '-b', 'topic')
        self.write('topic.swift')
        head = self.commit('topic')
        git(self.repo, 'checkout', '-q', 'main')
        self.write('main-only.swift')
        main = self.commit('main moves')
        self.assertEqual(AM.git_changed(str(self.repo), main, head), ['topic.swift'])
        self.assertEqual(AM.git_changed(str(self.repo), base, head), ['topic.swift'])

    def test_a_change_that_cannot_be_read_is_an_error(self) -> None:
        self.write('a')
        self.commit('base')
        with self.assertRaises(subprocess.CalledProcessError):
            AM.git_changed(str(self.repo), 'no-such-commit', 'HEAD')

    def test_a_name_with_a_non_ascii_letter_is_given_as_it_is(self) -> None:
        self.write('a')
        base = self.commit('empty')
        self.write('Café.swift')
        head = self.commit('add')
        self.assertEqual(AM.git_changed(str(self.repo), base, head), ['Café.swift'])

    def test_the_suites_of_the_test_files_of_the_package_are_read(self) -> None:
        self.write(f'{TESTS}/FooTests.swift', '@Suite("x")\nstruct FooTests {}\nstruct BarTests {}\n')
        self.write(f'{TESTS}/Sub/Plain.swift', 'struct Helper {}\n')
        self.write('apple/AgencyKit/Sources/AgencyModel/StoreTests.swift', 'struct StoreTests {}\n')
        self.write(f'{TESTS}/notes.md', 'struct DocTests {}\n')
        self.assertEqual(AM.declared_in(str(self.repo)), {f'{TESTS}/FooTests.swift': ['FooTests', 'BarTests'], f'{TESTS}/Sub/Plain.swift': []})


class Exercised(Repository):
    def test_the_plan_of_a_change_names_the_suites_that_exercise_the_source_from_the_files_of_the_package(self) -> None:
        self.write(f'{SRC}/Devices/DevicesStore.swift', STORE)
        self.write(f'{TESTS}/DevicesTests.swift', STORE_TESTS)
        self.write(f'{TESTS}/HeldTests.swift', HELD_TESTS)
        files = ['Sources/AgencyModel/Devices/DevicesStore.swift']
        self.assertEqual(AM.exercising_in(str(self.repo), [f'{SRC}/Devices/DevicesStore.swift', f'{SRC}/Gone.swift', 'docs/x.md']),
                         {files[0]: ['DevicesStoreTests', 'DevicesHeldTests']})

    def test_the_plan_command_judges_a_source_by_the_suites_that_exercise_it_and_not_by_the_one_of_its_name_alone(self) -> None:
        self.write(f'{SRC}/Devices/DevicesStore.swift', STORE)
        self.write(f'{TESTS}/DevicesTests.swift', STORE_TESTS)
        self.write(f'{TESTS}/HeldTests.swift', HELD_TESTS)
        out = self.repo / 'plan.json'
        with contextlib.redirect_stdout(io.StringIO()):
            AM.main(['plan', '--repo', str(self.repo), '--source', 'Sources/AgencyModel/Devices/DevicesStore.swift', '--out', str(out)])
        self.assertEqual(json.loads(out.read_text())['suites'], ['DevicesHeldTests', 'DevicesStoreTests'])


class Running(unittest.TestCase):
    def test_the_exit_code_of_a_process_that_ends_is_given(self) -> None:
        self.assertEqual(AM.run_muter(['sh', '-c', 'exit 3'], '.', 30), (3, False))
        self.assertEqual(AM.run_muter(['true'], '.', 30), (0, False))

    def test_a_process_that_outlives_the_limit_is_killed_with_what_it_started(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            marker = Path(directory) / 'grandchild-lived'
            script = f'(sleep 1.5; touch {marker}) & wait'
            self.assertEqual(AM.run_muter(['sh', '-c', script], directory, 1), (None, True))
            subprocess.run(['sleep', '1.2'], check=True)
            self.assertFalse(marker.exists())

    def test_the_process_runs_in_the_directory_given(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            self.assertEqual(AM.run_muter(['sh', '-c', 'pwd -P > where'], directory, 30), (0, False))
            self.assertEqual((Path(directory) / 'where').read_text().strip(), str(Path(directory).resolve()))


FAKE = """#!/bin/sh
# a stand-in for Muter: it records its arguments and the configuration it was given, and writes the report it is told to
printf '%s\\n' "$@" > "$(dirname "$0")/arguments"
printf '%s\\n' "$*" >> "$(dirname "$0")/calls"
all="$*"
while [ $# -gt 0 ]; do case "$1" in -c) cat "$2" > "$(dirname "$0")/configuration";; --output) cp "$(dirname "$0")/report.json" "$2" 2>/dev/null;; esac; shift; done
exit "$(cat "$(dirname "$0")/exit-code" 2>/dev/null || echo 0)"
"""


class Commands(Repository):
    def fake_muter(self, report: dict | None, code: int = 0, script: str = FAKE) -> Path:
        bin_dir = self.repo / 'bin'
        bin_dir.mkdir(exist_ok=True)
        muter = bin_dir / 'muter'
        muter.write_text(script)
        muter.chmod(muter.stat().st_mode | stat.S_IEXEC)
        if report is not None:
            (bin_dir / 'report.json').write_text(json.dumps(report))
        (bin_dir / 'exit-code').write_text(str(code))
        return muter

    def call(self, *args: str) -> tuple[int, str]:
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            code = AM.main(list(args))
        return code, out.getvalue()

    def plan_file(self, files: list[str], suites: list[str], not_judged: list[dict[str, str]] | None = None) -> Path:
        path = self.repo / 'plan.json'
        path.write_text(json.dumps(AM.Plan(files, suites, not_judged or [])._asdict()))
        (self.repo / AM.PACKAGE).mkdir(parents=True, exist_ok=True)
        return path

    def test_the_plan_of_named_files_says_that_something_is_judged(self) -> None:
        self.write(f'{TESTS}/WindowForecastTests.swift', 'struct WindowForecastTests {}\n')
        code, out = self.call('plan', '--repo', str(self.repo), '--source', 'Sources/AgencyModel/WindowForecast.swift', '--out', str(self.repo / 'plan.json'))
        self.assertEqual((code, out), (0, 'judged=true\n'))
        plan = json.loads((self.repo / 'plan.json').read_text())
        self.assertEqual(plan, {'files': ['Sources/AgencyModel/WindowForecast.swift'], 'suites': ['WindowForecastTests'], 'not_judged': []})

    def test_the_plan_of_a_change_with_no_file_to_judge_says_so(self) -> None:
        self.write(f'{TESTS}/FooTests.swift', 'struct FooTests {}\n')
        base = self.commit('base')
        self.write('docs/apple.md')
        head = self.commit('docs')
        code, out = self.call('plan', '--repo', str(self.repo), '--base', base, '--head', head, '--out', str(self.repo / 'plan.json'))
        self.assertEqual((code, out), (0, 'judged=false\n'))
        self.assertEqual(json.loads((self.repo / 'plan.json').read_text()), {'files': [], 'suites': [], 'not_judged': []})

    def test_the_plan_of_a_change_reads_the_files_it_changed(self) -> None:
        self.write(f'{TESTS}/FooTests.swift', 'struct FooTests {}\n')
        base = self.commit('base')
        self.write(f'{SRC}/Foo.swift')
        self.write(f'{SRC}/Lonely.swift')
        head = self.commit('change')
        code, out = self.call('plan', '--repo', str(self.repo), '--base', base, '--head', head, '--out', str(self.repo / 'plan.json'))
        self.assertEqual((code, out), (0, 'judged=true\n'))
        plan = json.loads((self.repo / 'plan.json').read_text())
        self.assertEqual((plan['files'], plan['suites'], plan['not_judged'][0]['reason']), (['Sources/AgencyModel/Foo.swift'], ['FooTests'], 'no suite named LonelyTests, none that names a type of it, and no test file changed'))

    def test_a_plan_with_neither_a_change_nor_files_is_refused(self) -> None:
        with contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
            self.call('plan', '--repo', str(self.repo), '--base', 'a', '--out', str(self.repo / 'plan.json'))

    def test_a_run_gives_muter_each_file_in_its_own_run_with_the_filter_and_its_own_report_to_write(self) -> None:
        muter = self.fake_muter(REPORT)
        plan = self.plan_file(['Sources/A.swift', 'Sources/B.swift'], ['ATests', 'BTests'])
        out_file = self.repo / 'out' / 'result.json'
        out_file.parent.mkdir()
        code, text = self.call('run', '--repo', str(self.repo), '--plan', str(plan), '--muter', str(muter), '--out', str(out_file))
        self.assertEqual(code, 0)
        work = out_file.parent.resolve()
        calls = (muter.parent / 'calls').read_text().splitlines()
        self.assertEqual(calls, [
            f'run --skip-update-check --skip-coverage -c {work / "muter.conf.yml"} --files-to-mutate Sources/A.swift --format json --output {work / "muter-report-0.json"}',
            f'run --skip-update-check --skip-coverage -c {work / "muter.conf.yml"} --files-to-mutate Sources/B.swift --format json --output {work / "muter-report-1.json"}'])
        self.assertEqual((muter.parent / 'configuration').read_text(), AM.muter_config(['ATests', 'BTests']))
        result = json.loads(out_file.read_text())
        self.assertEqual(result['judged'], ['Sources/A.swift', 'Sources/B.swift'])
        self.assertEqual((result['mutants'], result['caught'], result['survived'], result['error']), (10, 2, 2, None))
        self.assertIn('2 survived', text)

    def test_a_run_that_hits_the_limit_on_a_later_file_keeps_the_verdicts_of_the_files_before_it(self) -> None:
        script = FAKE.replace('while [ $# -gt 0 ]', 'case "$*" in *Sources/B.swift*) sleep 30;; esac\nwhile [ $# -gt 0 ]', 1)
        muter = self.fake_muter(REPORT, script=script)
        plan = self.plan_file(['Sources/A.swift', 'Sources/B.swift', 'Sources/C.swift'], ['ATests'])
        code, text = self.call('run', '--repo', str(self.repo), '--plan', str(plan), '--muter', str(muter), '--limit', '2', '--out', str(self.repo / 'result.json'))
        self.assertEqual(code, 0)
        result = json.loads((self.repo / 'result.json').read_text())
        self.assertEqual((result['limitReached'], result['judged'], result['error']), (True, ['Sources/A.swift'], 'the time limit was reached'))
        self.assertEqual(result['notJudged'], [{'file': 'Sources/B.swift', 'reason': 'the time limit was reached'}, {'file': 'Sources/C.swift', 'reason': 'the time limit was reached'}])
        self.assertEqual((result['mutants'], result['survived']), (5, 1))
        self.assertEqual(len((muter.parent / 'calls').read_text().splitlines()), 2, 'the file after the one that hit the limit was not started')
        self.assertIn('1 files judged by `ATests`: 5 mutants', text)
        self.assertIn('- `Sources/C.swift`: the time limit was reached', text)

    def test_the_smallest_file_is_run_first_and_the_ones_after_the_limit_are_the_larger(self) -> None:
        script = FAKE.replace('while [ $# -gt 0 ]', 'case "$*" in *Sources/Small.swift*) ;; *) sleep 30;; esac\nwhile [ $# -gt 0 ]', 1)
        muter = self.fake_muter(REPORT, script=script)
        plan = self.plan_file(['Sources/Big.swift', 'Sources/Small.swift', 'Sources/Medium.swift'], ['ATests'])
        (self.repo / AM.PACKAGE / 'Sources').mkdir()
        for name, size in (('Big', 300), ('Small', 10), ('Medium', 100)):
            (self.repo / AM.PACKAGE / 'Sources' / f'{name}.swift').write_text('x' * size)
        self.call('run', '--repo', str(self.repo), '--plan', str(plan), '--muter', str(muter), '--limit', '2', '--out', str(self.repo / 'result.json'))
        result = json.loads((self.repo / 'result.json').read_text())
        self.assertEqual(result['judged'], ['Sources/Small.swift'])
        self.assertEqual([one['file'] for one in result['notJudged']], ['Sources/Medium.swift', 'Sources/Big.swift'])
        self.assertEqual([line.split('--files-to-mutate ')[1].split(' ')[0] for line in (muter.parent / 'calls').read_text().splitlines()], ['Sources/Small.swift', 'Sources/Medium.swift'])

    def test_a_file_that_is_not_there_is_of_no_size_and_runs_before_one_that_has_a_byte(self) -> None:
        muter = self.fake_muter(REPORT)
        plan = self.plan_file(['Sources/A.swift', 'Sources/Z.swift'], ['ATests'])
        (self.repo / AM.PACKAGE / 'Sources').mkdir()
        (self.repo / AM.PACKAGE / 'Sources' / 'A.swift').write_text('x')
        self.call('run', '--repo', str(self.repo), '--plan', str(plan), '--muter', str(muter), '--out', str(self.repo / 'result.json'))
        self.assertEqual([line.split('--files-to-mutate ')[1].split(' ')[0] for line in (muter.parent / 'calls').read_text().splitlines()], ['Sources/Z.swift', 'Sources/A.swift'])

    def test_files_of_one_size_are_run_in_the_order_of_their_names(self) -> None:
        muter = self.fake_muter(REPORT)
        plan = self.plan_file(['Sources/B.swift', 'Sources/A.swift'], ['ATests'])
        (self.repo / AM.PACKAGE / 'Sources').mkdir()
        for name in ('A', 'B'):
            (self.repo / AM.PACKAGE / 'Sources' / f'{name}.swift').write_text('x')
        self.call('run', '--repo', str(self.repo), '--plan', str(plan), '--muter', str(muter), '--out', str(self.repo / 'result.json'))
        self.assertEqual([line.split('--files-to-mutate ')[1].split(' ')[0] for line in (muter.parent / 'calls').read_text().splitlines()], ['Sources/A.swift', 'Sources/B.swift'])

    def test_a_file_is_not_started_when_no_time_is_left(self) -> None:
        muter = self.fake_muter(REPORT)
        plan = self.plan_file(['Sources/A.swift', 'Sources/B.swift'], ['ATests'])
        self.call('run', '--repo', str(self.repo), '--plan', str(plan), '--muter', str(muter), '--limit', '0', '--out', str(self.repo / 'result.json'))
        result = json.loads((self.repo / 'result.json').read_text())
        self.assertEqual((result['limitReached'], result['judged'], [one['file'] for one in result['notJudged']]), (True, [], ['Sources/A.swift', 'Sources/B.swift']))
        self.assertFalse((muter.parent / 'calls').exists())

    def test_each_file_is_given_the_time_that_is_left_of_the_limit(self) -> None:
        script = FAKE.replace('while [ $# -gt 0 ]', 'sleep 1.2\nwhile [ $# -gt 0 ]', 1)
        muter = self.fake_muter(REPORT, script=script)
        plan = self.plan_file(['Sources/A.swift', 'Sources/B.swift'], ['ATests'])
        self.call('run', '--repo', str(self.repo), '--plan', str(plan), '--muter', str(muter), '--limit', '2', '--out', str(self.repo / 'result.json'))
        result = json.loads((self.repo / 'result.json').read_text())
        self.assertEqual((result['judged'], result['limitReached']), (['Sources/A.swift'], True), 'a second file of 1.2 s is not given a whole limit of 2 s again')

    def test_a_file_whose_run_wrote_no_report_is_named_and_the_others_are_judged(self) -> None:
        script = FAKE.replace('exit "$(cat', 'case "$all" in *Sources/B.swift*) exit 3;; esac\nexit "$(cat', 1)
        script = script.replace('cp "$(dirname "$0")/report.json" "$2" 2>/dev/null', 'case "$all" in *Sources/B.swift*) ;; *) cp "$(dirname "$0")/report.json" "$2";; esac')
        muter = self.fake_muter(REPORT, script=script)
        plan = self.plan_file(['Sources/A.swift', 'Sources/B.swift', 'Sources/C.swift'], ['ATests'])
        code, text = self.call('run', '--repo', str(self.repo), '--plan', str(plan), '--muter', str(muter), '--out', str(self.repo / 'result.json'))
        self.assertEqual(code, 1)
        result = json.loads((self.repo / 'result.json').read_text())
        self.assertEqual((result['judged'], result['limitReached'], result['error']), (['Sources/A.swift', 'Sources/C.swift'], False, 'Muter exited with 3 and wrote no report'))
        self.assertEqual(result['notJudged'], [{'file': 'Sources/B.swift', 'reason': 'Muter exited with 3 and wrote no report'}])
        self.assertIn('- `Sources/B.swift`: Muter exited with 3 and wrote no report', text)

    def nothing_to_change(self, exit_code: int, said: str) -> Path:
        """A Muter that finds nothing to change in B: it says so (or says `said`), exits with `exit_code` and writes no report; for the others it judges."""
        script = FAKE.replace('exit "$(cat', f'case "$all" in *Sources/B.swift*) echo "{said}"; exit {exit_code};; esac\nexit "$(cat', 1)
        script = script.replace('cp "$(dirname "$0")/report.json" "$2" 2>/dev/null', 'case "$all" in *Sources/B.swift*) ;; *) cp "$(dirname "$0")/report.json" "$2";; esac')
        return self.fake_muter(REPORT, script=script)

    def test_a_file_muter_finds_nothing_in_to_change_is_named_and_does_not_break_the_run(self) -> None:
        muter = self.nothing_to_change(255, "Muter wasn't able to discover any code it could mutation test.")
        plan = self.plan_file(['Sources/A.swift', 'Sources/B.swift', 'Sources/C.swift'], ['ATests'])
        code, text = self.call('run', '--repo', str(self.repo), '--plan', str(plan), '--muter', str(muter), '--out', str(self.repo / 'result.json'))
        self.assertEqual(code, 0)
        result = json.loads((self.repo / 'result.json').read_text())
        self.assertEqual((result['judged'], result['limitReached'], result['error']), (['Sources/A.swift', 'Sources/C.swift'], False, None))
        self.assertEqual(result['notJudged'], [{'file': 'Sources/B.swift', 'reason': 'Muter finds nothing in it to change'}])
        self.assertIn('- `Sources/B.swift`: Muter finds nothing in it to change', text)
        self.assertIn("wasn't able to discover any code", text, 'what Muter printed is in the log of the run')

    def test_an_exit_of_255_that_does_not_say_there_was_nothing_to_change_is_a_run_that_broke(self) -> None:
        muter = self.nothing_to_change(255, 'a crash')
        plan = self.plan_file(['Sources/A.swift', 'Sources/B.swift'], ['ATests'])
        code, _ = self.call('run', '--repo', str(self.repo), '--plan', str(plan), '--muter', str(muter), '--out', str(self.repo / 'result.json'))
        self.assertEqual(code, 1)
        self.assertEqual(json.loads((self.repo / 'result.json').read_text())['notJudged'], [{'file': 'Sources/B.swift', 'reason': 'Muter exited with 255 and wrote no report'}])

    def test_the_words_of_nothing_to_change_with_another_exit_are_a_run_that_broke(self) -> None:
        muter = self.nothing_to_change(3, "Muter wasn't able to discover any code it could mutation test.")
        plan = self.plan_file(['Sources/A.swift', 'Sources/B.swift'], ['ATests'])
        code, _ = self.call('run', '--repo', str(self.repo), '--plan', str(plan), '--muter', str(muter), '--out', str(self.repo / 'result.json'))
        self.assertEqual(code, 1)

    def test_a_report_left_by_an_earlier_run_is_not_taken_for_the_verdict_of_a_file(self) -> None:
        muter = self.fake_muter(None, code=3)
        plan = self.plan_file(['Sources/A.swift'], ['ATests'])
        (self.repo / 'muter-report-0.json').write_text(json.dumps(REPORT))
        code, _ = self.call('run', '--repo', str(self.repo), '--plan', str(plan), '--muter', str(muter), '--out', str(self.repo / 'result.json'))
        self.assertEqual(code, 1)
        self.assertEqual(json.loads((self.repo / 'result.json').read_text())['judged'], [])

    def test_a_run_with_no_file_to_judge_does_not_start_muter_and_names_what_was_left_out(self) -> None:
        plan = self.plan_file([], [], [{'file': 'Sources/C.swift', 'reason': 'no suite named CTests'}])
        code, text = self.call('run', '--repo', str(self.repo), '--plan', str(plan), '--muter', str(self.repo / 'no-such-muter'), '--out', str(self.repo / 'result.json'))
        self.assertEqual(code, 0)
        result = json.loads((self.repo / 'result.json').read_text())
        self.assertEqual((result['judged'], result['mutants'], result['seconds'], result['error'], result['limitReached']), ([], 0, 0, None, False))
        self.assertEqual(result['notJudged'], [{'file': 'Sources/C.swift', 'reason': 'no suite named CTests'}])
        self.assertIn('- `Sources/C.swift`: no suite named CTests', text)
        self.assertFalse((self.repo / 'muter.conf.yml').exists())

    def test_a_run_gives_muter_the_file_with_its_views_fenced_and_puts_it_back(self) -> None:
        script = FAKE.replace('exit "$(cat', 'cat "Sources/A.swift" > "$(dirname "$0")/seen"\nexit "$(cat', 1)
        muter = self.fake_muter(REPORT, script=script)
        plan = self.plan_file(['Sources/A.swift'], ['ATests'])
        (self.repo / AM.PACKAGE / 'Sources').mkdir()
        source = self.repo / AM.PACKAGE / 'Sources' / 'A.swift'
        source.write_text(VIEWS)
        code, text = self.call('run', '--repo', str(self.repo), '--plan', str(plan), '--muter', str(muter), '--out', str(self.repo / 'result.json'))
        self.assertEqual(code, 0)
        self.assertEqual((muter.parent / 'seen').read_text(), AM.fence_views(VIEWS)[0])
        self.assertEqual(source.read_text(), VIEWS)
        self.assertEqual(json.loads((self.repo / 'result.json').read_text())['viewsLeftOut'], [{'file': 'Sources/A.swift', 'functions': 2}])
        self.assertIn('- `Sources/A.swift`: 2', text)

    def test_a_run_of_muter_that_writes_no_report_fails(self) -> None:
        muter = self.fake_muter(None, code=3)
        plan = self.plan_file(['Sources/A.swift'], ['ATests'])
        code, text = self.call('run', '--repo', str(self.repo), '--plan', str(plan), '--muter', str(muter), '--out', str(self.repo / 'result.json'))
        self.assertEqual(code, 1)
        self.assertIn('Muter exited with 3 and wrote no report', text)
        self.assertEqual(json.loads((self.repo / 'result.json').read_text())['error'], 'Muter exited with 3 and wrote no report')

    def test_a_run_that_hits_the_limit_ends_with_a_summary_that_names_the_files(self) -> None:
        muter = self.fake_muter(None, script='#!/bin/sh\nsleep 30\n')
        plan = self.plan_file(['Sources/A.swift'], ['ATests'])
        code, text = self.call('run', '--repo', str(self.repo), '--plan', str(plan), '--muter', str(muter), '--limit', '1', '--out', str(self.repo / 'result.json'))
        self.assertEqual(code, 0)
        result = json.loads((self.repo / 'result.json').read_text())
        self.assertEqual((result['limitReached'], result['judged'], result['notJudged']), (True, [], [{'file': 'Sources/A.swift', 'reason': 'the time limit was reached'}]))
        self.assertIn('The run did not end: the time limit was reached', text)

    def test_the_limit_is_twenty_five_minutes_and_the_cap_twelve_files(self) -> None:
        self.assertEqual((AM.LIMIT_SECONDS, AM.MAX_FILES, AM.MAX_SUITES), (1500, 12, 30))

    def test_the_seconds_of_a_run_are_the_time_it_took(self) -> None:
        muter = self.fake_muter(REPORT)
        plan = self.plan_file(['Sources/A.swift'], ['ATests'])
        self.call('run', '--repo', str(self.repo), '--plan', str(plan), '--muter', str(muter), '--out', str(self.repo / 'result.json'))
        self.assertIn(json.loads((self.repo / 'result.json').read_text())['seconds'], range(0, 30))
        slow = self.fake_muter(None, script='#!/bin/sh\nsleep 30\n')
        self.call('run', '--repo', str(self.repo), '--plan', str(plan), '--muter', str(slow), '--limit', '1', '--out', str(self.repo / 'slow.json'))
        self.assertIn(json.loads((self.repo / 'slow.json').read_text())['seconds'], range(1, 10))

    def test_each_argument_a_command_needs_is_required(self) -> None:
        source = ['--source', 'Sources/A.swift']
        calls = [[], ['plan', *source], ['run', '--muter', 'm', '--out', 'o'], ['run', '--plan', 'p', '--out', 'o'], ['run', '--plan', 'p', '--muter', 'm']]
        for arguments in calls:
            with self.subTest(arguments=arguments), contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
                self.call(*arguments)

    def test_the_script_ends_with_the_code_of_its_command(self) -> None:
        script = str(ROOT / 'scripts' / 'ci' / 'apple_mutants.py')
        self.write(f'{TESTS}/FooTests.swift', 'struct FooTests {}\n')
        done = subprocess.run([sys.executable, '-I', '-B', script, 'plan', '--repo', str(self.repo), '--source', 'Sources/AgencyModel/Foo.swift', '--out', str(self.repo / 'plan.json')],
                              capture_output=True, text=True)
        self.assertEqual((done.returncode, done.stdout), (0, 'judged=true\n'))
        muter = self.fake_muter(None, code=3)
        self.plan_file(['Sources/A.swift'], ['ATests'])
        failed = subprocess.run([sys.executable, '-I', '-B', script, 'run', '--repo', str(self.repo), '--plan', str(self.repo / 'plan.json'), '--muter', str(muter),
                                 '--out', str(self.repo / 'result.json')], capture_output=True, text=True)
        self.assertEqual(failed.returncode, 1)


if __name__ == '__main__':
    unittest.main()
