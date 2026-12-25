//! The rows of depth and size: a page of any length up to the node's limit, whose first script nests one kind of
//! bracket (or a chain of operators with none) to any depth up to twice [`MAX_NESTING`], and whose second script is a
//! loop that never ends. The first is refused unparsed exactly when it nests past the limit, and the loop is named at
//! its own place however long the page before it is.
#![no_main]

use agency_page_check::{check, Finding, MAX_NESTING};
use libfuzzer_sys::fuzz_target;

/// The most characters of a page (agency-proto's `page::limits::HTML`): the node refuses a longer one unchecked.
const HTML: usize = 200_000;
/// The longest chain of operators with no bracket that the fuzz feeds in its own process; a longer one is the case
/// the node's process for the check is for (agency-node's `page_check_isolated` tests).
const LONGEST_CHAIN: usize = 4096;
const STACK: usize = 256 * 1024 * 1024;

fuzz_target!(|bytes: &[u8]| {
    let [kind, filler, depth_high, depth_low, size @ ..] = bytes else {
        return;
    };
    let depth = usize::from(u16::from_be_bytes([*depth_high, *depth_low])) % (2 * MAX_NESTING + 2);
    let size = size
        .iter()
        .fold(0usize, |size, byte| (size << 8 | usize::from(*byte)) % HTML);
    let (open, close, bracketed) = match kind % 5 {
        0 => ("(", ")", true),
        1 => ("[", "]", true),
        2 => ("{", "}", true),
        3 => ("f(", ")", true),
        _ => ("!", "", false),
    };
    let depth = if bracketed {
        depth
    } else {
        depth * LONGEST_CHAIN / (2 * MAX_NESTING + 1)
    };
    let filler = ["a", "😀", "\n", " ", "é"][usize::from(*filler) % 5];
    let before = filler.repeat(size);
    let nested = format!("{}x{}", open.repeat(depth), close.repeat(depth));
    let html = format!("{before}<script>{nested}</script><script>while (true) {{}}</script>");
    let deep_at = (bracketed && depth > MAX_NESTING)
        .then(|| before.len() + "<script>".len() + MAX_NESTING * open.len() + open.len() - 1);
    let loop_at = html.rfind("while").unwrap();
    let found = std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || {
            check(&html)
                .into_iter()
                .zip(std::iter::repeat(html))
                .collect::<Vec<_>>()
        })
        .unwrap()
        .join()
        .unwrap();
    let Some((_, html)) = found.first() else {
        panic!("the loop of a page {size} characters long, nested {depth} deep, was not found");
    };
    let mut expected = vec![];
    if let Some(at) = deep_at {
        let (line, column) = place(html, at);
        expected.push(Finding::TooDeep { line, column });
    }
    let (line, column) = place(html, loop_at);
    expected.push(Finding::EndlessLoop { line, column });
    let found: Vec<Finding> = found.into_iter().map(|(finding, _)| finding).collect();
    assert_eq!(
        found, expected,
        "a page {size} characters long, nested {depth} deep"
    );
});

/// The line and the column (both from 1, the column in characters) of the byte `at`.
fn place(html: &str, at: usize) -> (usize, usize) {
    let before = &html[..at];
    let line_start = before.rfind('\n').map_or(0, |newline| newline + 1);
    (
        before.matches('\n').count() + 1,
        before[line_start..].chars().count() + 1,
    )
}
