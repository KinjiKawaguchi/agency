use super::*;
use proptest::prelude::*;

fn page(script: &str) -> String {
    format!("<!doctype html>\n<h1>Raise it?</h1>\n<script>\n{script}\n</script>\n")
}

/// The findings of one script, each as (is an endless loop, line in the script from 1, column).
fn found_in(script: &str) -> Vec<Finding> {
    check(&page(script))
        .into_iter()
        .map(|finding| match finding {
            Finding::EndlessLoop { line, column } => Finding::EndlessLoop {
                line: line - 3,
                column,
            },
            Finding::TooDeep { line, column } => Finding::TooDeep {
                line: line - 3,
                column,
            },
        })
        .collect()
}

fn endless_at(line: usize, column: usize) -> Vec<Finding> {
    vec![Finding::EndlessLoop { line, column }]
}

#[test]
fn finds_each_loop_whose_condition_is_always_true_and_that_nothing_leaves() {
    for script in [
        "while (true) {}",
        "while (1) { draw(); }",
        "while (-1) draw();",
        "while (+2.5) {}",
        "while ('go') {}",
        "while ((true)) {}",
        "while (!0) {}",
        "while (!!1) {}",
        "while (!'') {}",
        "while (!null) {}",
        "while ([]) {}",
        "while ({}) {}",
        "for (;;) {}",
        "for (let i = 0; ; i++) {}",
        "for (let i = 0; true; i++) { i--; }",
        "do { draw(); } while (true);",
    ] {
        assert_eq!(found_in(script), endless_at(1, 1), "{script}");
    }
}

#[test]
fn leaves_a_loop_whose_condition_can_be_false() {
    for script in [
        "while (i < 3) { i++; }",
        "while (false) {}",
        "while (0) {}",
        "while (NaN) {}",
        "while (-0) {}",
        "while (+0) {}",
        "while (-x) {}",
        "while (void 1) {}",
        "while ('') {}",
        "while (!1) {}",
        "while (!!0) {}",
        "while (!x) {}",
        "while (null) {}",
        "while (go()) {}",
        "while (await ready) {}",
        "for (let i = 0; i < 3; i++) {}",
        "for (const x of xs) {}",
        "for (const k in o) {}",
        "do {} while (more);",
    ] {
        assert_eq!(found_in(script), vec![], "{script}");
    }
}

#[test]
fn leaves_a_loop_with_a_way_out() {
    for script in [
        "while (true) { if (done()) break; }",
        "while (true) { if (done()) throw new Error('x'); }",
        "function f() { while (true) { if (done()) return 1; } }",
        "function* f() { while (true) { yield 1; } }",
        "async function f() { while (true) { await tick(); } }",
        "async function f() { for (;;) { for await (const x of xs) {} } }",
        "async function f() { for (;; await tick()) {} }",
        "async function f() { while ([await tick()]) {} }",
        "function* f() { do {} while ([yield]); }",
        "async function f() { for (; [await tick()]; ) {} }",
        "outer: while (true) { while (true) { break outer; } }",
        "outer: for (;;) { for (;;) { break outer; } }",
        "outer: for (;;) { inner: for (;;) { if (x) continue inner; break outer; } }",
        "a: b: while (true) { break a; }",
        "a: { while (true) { break a; } }",
        "while (true) { try { step(); } catch (e) { break; } }",
        "function f() { while (true) { switch (x) { case 1: return; } } }",
        "function f() { while (true) { do { return; } while (x); } }",
        "function f() { while (true) { for (const k in o) { return; } } }",
        "while (true) { for (;;) { break; } break; }",
        "while (true) { switch (x) { case 1: break; } break; }",
    ] {
        assert_eq!(found_in(script), vec![], "{script}");
    }
}

#[test]
fn a_way_out_of_something_else_is_not_a_way_out_of_the_loop() {
    for script in [
        "while (true) { for (;;) { break; } }",
        "while (true) { do { break; } while (x); }",
        "while (true) { for (const x of xs) { break; } }",
        "while (true) { for (const k in o) { break; } }",
        "while (true) { while (x) { break; } }",
        "while (true) { switch (x) { case 1: break; } }",
        "while (true) { inner: { break inner; } }",
        "while (true) { inner: for (;;) { continue inner; } }",
        "a: while (true) { continue a; }",
        "a: b: while (true) { continue b; }",
        "while (true) { (function () { return 1; })(); }",
        "while (true) { const f = () => { throw 1; }; }",
        "while (true) { function g() { return; } }",
        "while (true) { class C { m() { return 1; } } }",
        "while (true) { const g = function* () { yield 1; }; }",
        "while (true) { const g = async () => { await 1; }; }",
    ] {
        let first_loop = ["while", "for", "do "]
            .iter()
            .filter_map(|keyword| script.find(keyword))
            .min()
            .unwrap();
        let found = found_in(script);
        assert!(
            found.contains(&Finding::EndlessLoop {
                line: 1,
                column: first_loop + 1
            }),
            "{script}: {found:?}"
        );
    }
}

#[test]
fn names_the_loop_that_never_ends_by_its_own_place() {
    let script = "let n = 0;\nwhile (n < 3) n++;\n  outer: for (;;) {\n    while (true) { continue outer; }\n  }";
    assert_eq!(found_in(script), endless_at(3, 10));
    let script = "a: while (true) { while (true) { continue a; } }";
    assert_eq!(found_in(script), endless_at(1, 4));
}

#[test]
fn counts_columns_in_characters_and_lines_across_scripts() {
    let html = "<p>é</p><script>x()</script>\n<p>ü</p><script>\n  ÿ = 1; for(;;){}</script>";
    assert_eq!(
        check(html),
        vec![Finding::EndlessLoop {
            line: 3,
            column: 10
        }]
    );
}

#[test]
fn checks_a_module_and_leaves_what_is_not_run() {
    let html = concat!(
        "<script type=module>await ready; while (true) {}</script>\n",
        "<script type=application/json>{\"while (true) {}\": 1}</script>\n",
        "<script src=lib.js>while (true) {}</script>\n",
        "<!-- <script>while (true) {}</script> -->\n",
        "<p>while (true) {}</p>\n",
    );
    assert_eq!(
        check(html),
        vec![Finding::EndlessLoop {
            line: 1,
            column: 34
        }]
    );
}

#[test]
fn leaves_a_script_that_does_not_parse() {
    assert_eq!(found_in("while (true) { break; } }}} let let = ;"), vec![]);
    assert_eq!(found_in("while (true) {"), vec![]);
}

#[test]
fn refuses_unparsed_a_script_nested_deeper_than_the_limit() {
    let deep = format!(
        "{}{}",
        "(".repeat(MAX_NESTING + 1),
        ")".repeat(MAX_NESTING + 1)
    );
    assert_eq!(
        found_in(&deep),
        vec![Finding::TooDeep {
            line: 1,
            column: MAX_NESTING + 1
        }]
    );
    let at_limit = format!(
        "x = {}1{}; while (true) {{}}",
        "[".repeat(MAX_NESTING - 1),
        "]".repeat(MAX_NESTING - 1)
    );
    assert_eq!(found_in(&at_limit), endless_at(1, 2 * MAX_NESTING + 6));
    let closed = "(".repeat(MAX_NESTING) + &")".repeat(MAX_NESTING) + &"{".repeat(MAX_NESTING);
    assert!(!found_in(&closed)
        .iter()
        .any(|f| matches!(f, Finding::TooDeep { .. })));
}

#[test]
fn names_at_most_the_limit_of_findings() {
    let script = "while (true) {}\n".repeat(MOST_FINDINGS + 5);
    assert_eq!(found_in(&script).len(), MOST_FINDINGS);
    let deep = format!("{}\n", "(".repeat(MAX_NESTING + 1)).repeat(MOST_FINDINGS + 5);
    let html = format!(
        "{}{}",
        "<script>while(1){}</script>".repeat(MOST_FINDINGS),
        page(&deep)
    );
    assert_eq!(check(&html).len(), MOST_FINDINGS);
}

#[test]
fn says_each_place_and_its_kind() {
    let said = said_of(&[
        Finding::EndlessLoop { line: 4, column: 5 },
        Finding::TooDeep { line: 9, column: 1 },
    ]);
    assert!(said.starts_with("The request was not filed"), "{said}");
    assert!(
        said.contains("line 4, column 5: this loop never ends"),
        "{said}"
    );
    assert!(
        said.contains(&format!(
            "line 9, column 1: the script nests brackets deeper than {MAX_NESTING}"
        )),
        "{said}"
    );
}

/// A stack as large as the one agency-node's check runs on in its own process.
const STACK: usize = 16 * 1024 * 1024;

/// Runs `check` on a stack as large as the child's, as the child does.
fn checked_on_the_childs_stack(html: String) -> Vec<Finding> {
    std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || check(&html))
        .unwrap()
        .join()
        .unwrap()
}

/// A statement around `inner`, chosen by `kind`: none of them is a way out of a loop.
fn wrapped(kind: u8, depth: usize, inner: &str) -> String {
    match kind % 6 {
        0 => format!("{{ {inner} }}"),
        1 => format!("if (x) {{ {inner} }} else {{ y(); }}"),
        2 => format!("try {{ {inner} }} catch (e) {{ z(); }}"),
        3 => format!("try {{ y(); }} finally {{ {inner} }}"),
        4 => format!("label{depth}: {{ {inner} }}"),
        _ => format!("if (x) y(); else {inner}"),
    }
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::default() })]

    /// Whatever text the page holds, the check ends with findings within its bounds, each at a place in the page.
    #[test]
    fn any_page_is_checked_within_bounds(html in "(<script>|</script>|<!--|-->|while|for|\\(|\\)|\\{|\\}|;|true|1|break|\n|.){0,400}") {
        let lines = html.lines().count().max(1) + 1;
        let found = checked_on_the_childs_stack(html);
        prop_assert!(found.len() <= MOST_FINDINGS);
        for finding in found {
            let (Finding::EndlessLoop { line, column } | Finding::TooDeep { line, column }) = finding;
            prop_assert!(line >= 1 && line <= lines && column >= 1);
        }
    }

    /// A loop that never ends is found at its own place, wherever it is in the page and whatever is around it.
    #[test]
    fn a_loop_that_never_ends_is_found_where_it_is(
        before in "[a-zA-Zé \n]{0,40}",
        indent in "[ \t]{0,6}",
        lines_before in 0usize..5,
        wraps in proptest::collection::vec(any::<u8>(), 0..6),
        head in prop_oneof![Just("while (true)"), Just("while (1)"), Just("for (;;)"), Just("while (!0)")],
    ) {
        let mut statement = format!("{head} {{ draw(); }}");
        for (depth, kind) in wraps.iter().enumerate() {
            statement = wrapped(*kind, depth, &statement);
        }
        let script = format!("{}{indent}{statement}", "x();\n".repeat(lines_before));
        let html = format!("{before}<script>{script}</script>");
        let at = html.find(head).unwrap();
        let line = html[..at].matches('\n').count() + 1;
        let column = html[..at].rsplit('\n').next().unwrap().chars().count() + 1;
        prop_assert_eq!(check(&html), vec![Finding::EndlessLoop { line, column }]);
    }

    /// A loop with a way out is never refused, however deep in its body the way out is.
    #[test]
    fn a_loop_with_a_way_out_is_never_refused(
        wraps in proptest::collection::vec(any::<u8>(), 0..8),
        exit in prop_oneof![Just("break;"), Just("return 1;"), Just("throw e;"), Just("yield 1;"), Just("break outer;")],
        head in prop_oneof![Just("while (true)"), Just("for (;;)"), Just("do"), Just("while (1)")],
    ) {
        let mut body = format!("if (done()) {exit}");
        for (depth, kind) in wraps.iter().enumerate() {
            body = wrapped(*kind, depth, &body);
        }
        let looped = if head == "do" {
            format!("do {{ {body} }} while (true);")
        } else {
            format!("{head} {{ {body} }}")
        };
        let script = format!("function* f() {{ outer: {looped} }}");
        prop_assert_eq!(found_in(&script), vec![]);
    }

    /// A refusal never holds the page's text: only its kinds, lines and columns.
    #[test]
    fn a_refusal_never_holds_the_page(marker in "[a-z]{12}", lines_before in 0usize..4) {
        let script = format!("{}const {marker} = 1; while (true) {{ {marker}++; }}", "\n".repeat(lines_before));
        let html = format!("<title>{marker}</title><script>{script}</script>");
        let said = said_of(&check(&html));
        prop_assert!(!said.contains(&marker), "{}", said);
        prop_assert!(!said.contains("const"), "{}", said);
    }

    /// Brackets nested past the limit are refused unparsed, and up to it they are parsed.
    #[test]
    fn nesting_is_refused_exactly_past_the_limit(depth in (MAX_NESTING - 3)..(MAX_NESTING + 3), open in prop_oneof![Just('('), Just('['), Just('{')]) {
        let close = match open { '(' => ')', '[' => ']', _ => '}' };
        let script = format!("{}{}", open.to_string().repeat(depth), close.to_string().repeat(depth));
        let deep = found_in(&script).iter().any(|f| matches!(f, Finding::TooDeep { .. }));
        prop_assert_eq!(deep, depth > MAX_NESTING);
    }
}

#[test]
fn names_a_loop_after_a_comment_closed_at_once_and_none_in_text_the_browser_does_not_run() {
    assert_eq!(
        check("<!--><script>while(1){}</script>"),
        vec![Finding::EndlessLoop {
            line: 1,
            column: 14
        }]
    );
    for html in [
        "<title><script>while(1){}</script></title>",
        "<div title=\"<script>while(1){}</script>\">a</div>",
        "<textarea><script>while(1){}</script></textarea>",
        "<style>/* <script>while(1){}</script> */</style>",
        "<noscript><script>while(1){}</script></noscript>",
        "<xmp><script>while(1){}</script></xmp>",
        "<script language=\"json\">while(1){}</script>",
    ] {
        assert_eq!(check(html), vec![], "{html}");
    }
}

#[test]
fn names_no_loop_in_a_template_or_a_classic_script_marked_nomodule() {
    for html in [
        "<template><script>while(1){}</script></template>",
        "<template><template></template><script>while(1){}</script></template>",
        "<script nomodule>while(1){}</script>",
    ] {
        assert_eq!(check(html), vec![], "{html}");
    }
    assert_eq!(
        check("<template></template><script type=module nomodule>while(1){}</script>"),
        vec![Finding::EndlessLoop {
            line: 1,
            column: 51
        }]
    );
}

/// Pages a browser finishes that the check still refuses, as protocol.md lists them: refusing fails closed, and each
/// is rare in a page an agent writes.
#[test]
fn refuses_the_listed_pages_that_would_finish() {
    for html in [
        "<script><!--<script></script><script>while(1){}</script>--></script>",
        "<script for=\"x\" event=\"y\">while(1){}</script>",
        "<html><head></head><frameset></frameset><script>while(1){}</script></html>",
        "<svg><![CDATA[ a > <script>while(1){}</script> ]]></svg>",
    ] {
        assert_ne!(check(html), vec![], "{html}");
    }
}
