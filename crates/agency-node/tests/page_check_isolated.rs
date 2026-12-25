//! The page check of `ask_owner` in a process of its own (`agency page-check`, agency#4642): what it finds comes back,
//! and a page that runs it out of stack or past its time limit is a page that could not be checked, never a crash of
//! the server that asked.
use agency_node::page_check::{Finding, NotChecked, Outcome, PageCheck, MAX_NESTING};
use agency_proto::page::limits;
use std::path::PathBuf;
use std::time::Duration;

mod common;

fn isolated() -> PageCheck {
    PageCheck::isolated(Some(common::page_check_program()))
}

#[tokio::test]
async fn names_a_loop_that_never_ends_from_its_own_process() {
    let html = "<h1>Raise it?</h1>\n<script>\n  for (;;) { draw(); }\n</script>";
    assert_eq!(
        isolated().outcome(html).await,
        Outcome::Found(vec![Finding::EndlessLoop { line: 3, column: 3 }])
    );
    let html = "<script>for (let i = 0; i < 3; i++) draw();</script>";
    assert_eq!(isolated().outcome(html).await, Outcome::Clean);
}

#[tokio::test]
async fn checks_a_page_nested_to_the_limit_and_one_at_its_longest() {
    // A call in a call nests the parser deepest of what a bracket opens: the check's stack holds it to the limit.
    let nested = format!("{}x{}", "f(".repeat(MAX_NESTING), ")".repeat(MAX_NESTING));
    let html = format!("<script>{nested}; while (true) {{}}</script>");
    assert_eq!(
        isolated().outcome(&html).await,
        Outcome::Found(vec![Finding::EndlessLoop {
            line: 1,
            column: 3 * MAX_NESTING + 12
        }])
    );
    // A page of the most characters, each of 4 bytes, is read whole: the loop at its end is found.
    let script = "<script>for (;;) {}</script>";
    let filler = "😀".repeat(limits::HTML - script.chars().count() - 1);
    let html = format!("{filler}\n{script}");
    assert_eq!(html.chars().count(), limits::HTML);
    assert_eq!(
        isolated().outcome(&html).await,
        Outcome::Found(vec![Finding::EndlessLoop { line: 2, column: 9 }])
    );
}

#[tokio::test]
async fn a_page_that_runs_the_parser_out_of_stack_could_not_be_checked() {
    // A chain of assignments nests the parser once for each `a=` with no bracket to count; at the page's limit it
    // needs more than the check's stack, in a build with optimizations and without.
    let chain = "a=".repeat(limits::HTML / 2 - 20);
    let html = format!("<script>{chain}1</script>");
    assert_eq!(
        isolated().outcome(&html).await,
        Outcome::NotChecked(NotChecked::Failed)
    );
}

#[tokio::test]
async fn a_check_past_its_time_limit_is_ended_and_could_not_be_checked() {
    // A page of the most characters takes the check far longer than a millisecond to start, read and parse; a limit
    // of zero would race the first poll of the exchange against the timer's first tick.
    let script = "<script>while (true) {}</script>";
    let html = format!("{}{script}", "😀".repeat(limits::HTML - script.len()));
    assert_eq!(
        isolated()
            .with_limit(Duration::from_millis(1))
            .outcome(&html)
            .await,
        Outcome::NotChecked(NotChecked::TookTooLong)
    );
}

#[tokio::test]
async fn a_program_that_cannot_be_started_could_not_be_checked() {
    let missing = PageCheck::isolated(Some(PathBuf::from("/nonexistent/agency")));
    assert_eq!(
        missing.outcome("<script></script>").await,
        Outcome::NotChecked(NotChecked::CouldNotStart)
    );
}

/// A crash of the check leaves no core file and no dump to a collector: before it reads the page, the process takes
/// its core limit to zero and makes itself not dumpable, which turns its own files under `/proc` to root's.
#[cfg(target_os = "linux")]
#[test]
fn the_check_process_cannot_dump_core_before_it_reads_the_page() {
    use std::process::{Command, Stdio};
    use std::time::Instant;
    let mut child = Command::new(common::page_check_program())
        .arg("page-check")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("the check starts");
    let proc = PathBuf::from(format!("/proc/{}", child.id()));
    let no_core = |limits: &str| {
        limits
            .lines()
            .find(|line| line.starts_with("Max core file size"))
            .is_some_and(|line| line.split_whitespace().skip(4).take(2).eq(["0", "0"]))
    };
    let started = Instant::now();
    let (mut dumpable, mut core) = (true, false);
    while (dumpable || !core) && started.elapsed() < Duration::from_secs(10) {
        dumpable = std::fs::read(proc.join("environ")).is_ok();
        core = std::fs::read_to_string(proc.join("limits")).is_ok_and(|limits| no_core(&limits));
        std::thread::sleep(Duration::from_millis(20));
    }
    child.kill().expect("the check is ended");
    child.wait().expect("the check is reaped");
    assert!(!dumpable, "the check process is still dumpable");
    assert!(core, "the check process may still write a core file");
}
