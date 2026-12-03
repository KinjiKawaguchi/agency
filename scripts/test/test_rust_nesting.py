"""scripts/ci/rust_nesting.py: the functions and macros written inside another function or macro (agency#1910)."""
import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "ci"))

import rust_nesting as rn  # noqa: E402


def nested(source: str) -> list[tuple[str, str, int, int]]:
    return [(item.kind, item.name, item.first_line, item.last_line) for item in rn.nested_items(source)]


def everything(source: str) -> list[tuple[str, str, int, int]]:
    return [(item.kind, item.name, item.first_line, item.last_line) for item in rn.items(source)]


class WhatIsNested(unittest.TestCase):
    def test_a_function_in_the_body_of_a_function_is_nested(self):
        source = "fn outer() {\n    fn inner() {\n        1\n    }\n    inner()\n}\n"
        self.assertEqual(nested(source), [("fn", "inner", 2, 4)])
        self.assertEqual([item[1] for item in everything(source)], ["outer", "inner"])

    def test_a_function_in_a_function_in_a_function_is_nested_and_so_is_the_middle_one(self):
        source = "fn a() {\n    fn b() {\n        fn c() {}\n    }\n}\n"
        self.assertEqual([item[1] for item in nested(source)], ["b", "c"])

    def test_a_method_of_an_impl_is_not_nested_but_a_method_of_an_impl_in_a_function_is(self):
        source = "impl A {\n    fn m(&self) {}\n}\nfn f() {\n    impl B {\n        fn n(&self) {}\n    }\n}\n"
        self.assertEqual([item[1] for item in nested(source)], ["n"])

    def test_a_macro_rules_in_a_function_is_nested_and_its_functions_are_too(self):
        source = "fn f() {\n    macro_rules! m {\n        () => { fn g() {} };\n    }\n}\n"
        self.assertEqual(nested(source), [("macro", "m", 2, 4), ("fn", "g", 3, 3)])

    def test_a_macro_rules_outside_a_function_is_not_nested(self):
        self.assertEqual(nested("macro_rules! m { () => { 1 }; }\n"), [])

    def test_the_attributes_and_qualifiers_of_an_item_are_part_of_it(self):
        source = ('fn f() {\n    #[cfg_attr(miri, mutants::skip)]\n    #[inline]\n    pub(crate) async unsafe fn g() {}\n'
                  '    #[macro_export]\n    macro_rules! m { () => {}; }\n    extern "C" fn h() {}\n}\n')
        self.assertEqual(nested(source), [("fn", "g", 2, 4), ("macro", "m", 5, 6), ("fn", "h", 7, 7)])

    def test_a_declaration_with_no_body_and_a_function_pointer_type_are_not_items(self):
        source = "trait T {\n    fn declared(&self) -> u32;\n}\nfn f(callback: fn(u32) -> bool) {\n    let g: fn() = f2;\n}\n"
        self.assertEqual(everything(source), [("fn", "f", 4, 6)])

    def test_the_braces_of_a_signature_are_skipped_to_find_the_body(self):
        source = "fn outer<T: Fn(u32) -> bool>(f: T) -> impl Fn(u32) -> u32\nwhere\n    T: Clone,\n{\n    fn inner() {}\n    |n| n\n}\n"
        self.assertEqual(nested(source), [("fn", "inner", 5, 5)])


class WhatIsNotCode(unittest.TestCase):
    def test_a_brace_or_fn_in_a_comment_or_a_string_is_not_code(self):
        source = ('fn f() {\n    // fn fake() {\n    /* fn fake2() { /* nested */ */\n    let s = "fn fake3() {";\n'
                  '    let r = r#"fn fake4() { " "#;\n    let b = br"fn fake5() {";\n}\nfn g() {}\n')
        self.assertEqual(everything(source), [("fn", "f", 1, 7), ("fn", "g", 8, 8)])

    def test_a_block_comment_inside_a_block_comment_ends_with_the_outer_one(self):
        source = "fn f() {\n    /* a /* b */ fn fake() {} */\n    fn inner() {}\n}\n"
        self.assertEqual(nested(source), [("fn", "inner", 3, 3)])

    def test_an_escaped_quote_does_not_end_a_string_and_a_quote_char_does_not_open_one(self):
        source = 'fn f() {\n    let s = "\\" fn fake() {}";\n    let q = \'\\"\';\n    fn inner() {}\n}\n'
        self.assertEqual(nested(source), [("fn", "inner", 4, 4)])

    def test_lines_are_counted_by_newline_alone(self):
        for separator in ("\r", "\x0b", "\x0c", "\x85", "\u2028"):
            with self.subTest(repr(separator)):
                source = f"// note{separator} x\nfn f() {{\n    fn inner() {{}}\n}}\n"
                self.assertEqual(nested(source), [("fn", "inner", 3, 3)])
                crlf = "fn f() {\r\n    fn inner() {}\r\n}\r\n"
                self.assertEqual(nested(crlf), [("fn", "inner", 2, 2)])

    def test_a_raw_identifier_is_one_name(self):
        self.assertEqual(everything("fn r#match() {}\n"), [("fn", "r#match", 1, 1)])

    def test_a_brace_in_the_parameters_is_not_the_body(self):
        source = "fn outer(a: [u8; { 1 }]) {\n    fn inner() {}\n}\n"
        self.assertEqual(nested(source), [("fn", "inner", 2, 2)])
        self.assertEqual(everything(source)[0][1:], ("outer", 1, 3))

    def test_the_attributes_above_an_extern_function_on_other_lines_are_part_of_it(self):
        source = 'fn f() {\n    #[skip]\n    pub\n    extern "C"\n    fn g() {}\n}\n'
        self.assertEqual(nested(source), [("fn", "g", 2, 5)])

    def test_a_character_literal_with_a_brace_or_a_quote_is_not_code(self):
        source = "fn f() {\n    let a = '{';\n    let b = '\"';\n    let c = '\\'';\n    let d = '\\u{7b}';\n    fn inner() {}\n}\n"
        self.assertEqual(nested(source), [("fn", "inner", 6, 6)])

    def test_a_lifetime_is_not_a_character_literal(self):
        source = "fn f<'a>(x: &'a str) -> &'a str {\n    fn inner<'b>(y: &'b str) -> &'b str { y }\n    inner(x)\n}\n"
        self.assertEqual(nested(source), [("fn", "inner", 2, 2)])

    def test_a_raw_identifier_named_fn_is_not_a_function(self):
        self.assertEqual(everything("fn f() {\n    let r#fn = 1;\n}\n"), [("fn", "f", 1, 3)])

    def test_the_lines_are_counted_through_multi_line_strings_and_comments(self):
        source = 'fn f() {\n    let s = "a\nb\nc";\n    /* x\n y */\n    fn inner() {}\n}\n'
        self.assertEqual(nested(source), [("fn", "inner", 7, 7)])

    def test_a_source_that_ends_in_the_middle_of_a_token_is_read_without_failing(self):
        for source in ('fn f() { let s = "abc', "fn f() { /* open", "fn f() { // end", "fn f() { let c = '", 'fn f() { r#"open'):
            with self.subTest(source):
                self.assertEqual(nested(source), [])


if __name__ == "__main__":
    unittest.main()
