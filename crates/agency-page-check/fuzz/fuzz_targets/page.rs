//! Any page an agent can write: the check ends, without a panic, with at most `MOST_FINDINGS` findings, each at a
//! line and a column of the page, and says nothing of the page but places. It runs on a large stack of its own: the
//! stack is bounded by agency-node's process for the check, not by the check (`agency_page_check`).
#![no_main]

use agency_page_check::{check, said_of, Finding, MOST_FINDINGS};
use libfuzzer_sys::fuzz_target;

const STACK: usize = 256 * 1024 * 1024;

fuzz_target!(|bytes: &[u8]| {
    let Ok(html) = std::str::from_utf8(bytes) else {
        return;
    };
    let html = html.to_owned();
    let lines = html.split('\n').count();
    let longest = html
        .split('\n')
        .map(|line| line.chars().count())
        .max()
        .unwrap_or(0);
    let found = std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || check(&html))
        .unwrap()
        .join()
        .unwrap();
    assert!(found.len() <= MOST_FINDINGS);
    for finding in &found {
        let (Finding::EndlessLoop { line, column } | Finding::TooDeep { line, column }) = *finding;
        assert!((1..=lines).contains(&line), "{finding:?} of {lines} lines");
        assert!((1..=longest + 1).contains(&column), "{finding:?}");
    }
    if !found.is_empty() {
        assert!(said_of(&found).is_ascii());
    }
});
