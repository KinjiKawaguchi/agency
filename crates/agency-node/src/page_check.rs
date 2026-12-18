//! The page check of `ask_owner` (agency_page_check, agency#4642) in a process of its own: `agency page-check` reads
//! one page on its standard input and writes its findings as one JSON array on its standard output, on a stack of
//! [`STACK`]. The parent gives it [`TIME_LIMIT`] and ends it after; a child that ends without an array (out of stack,
//! out of memory, or ended) is a page that could not be checked, and the request is not filed either. The child's
//! standard error is dropped and it writes no core file, so that nothing it holds, the page's text included, reaches a
//! log.
pub use agency_page_check::{check, Finding, MAX_NESTING, MOST_FINDINGS};
use agency_proto::page::limits;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// The stack the check runs on in its own process: a page nested up to [`MAX_NESTING`] parses in far less.
pub const STACK: usize = 16 * 1024 * 1024;

/// How long the check of one page may take before its process is ended and the page refused.
pub const TIME_LIMIT: Duration = Duration::from_secs(5);

/// What the check says of a page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Nothing found: the request may be filed.
    Clean,
    /// Findings, in the order of the page, at most [`MOST_FINDINGS`].
    Found(Vec<Finding>),
    /// The check did not finish within its bounds, or could not run.
    NotChecked(NotChecked),
}

/// Why a page could not be checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotChecked {
    /// It took longer than [`TIME_LIMIT`].
    TookTooLong,
    /// Its process ended without an answer: the page ran it out of stack or memory, or it failed.
    Failed,
    /// Its process could not be started.
    CouldNotStart,
}

/// What the agent is told when the request is not filed, or `None` when it may be. It names places and kinds only.
pub fn refusal(outcome: &Outcome) -> Option<String> {
    let why = match outcome {
        Outcome::Clean => return None,
        Outcome::Found(findings) => return Some(agency_page_check::said_of(findings)),
        Outcome::NotChecked(NotChecked::TookTooLong) => format!("the check took longer than {} seconds", TIME_LIMIT.as_secs()),
        Outcome::NotChecked(NotChecked::Failed) => "the check ran out of room: a script nests too deeply, or a chain of operators is too long".to_owned(),
        Outcome::NotChecked(NotChecked::CouldNotStart) => "the check could not start; if the agency program was updated, start this MCP server again".to_owned(),
    };
    Some(format!(
        "The request was not filed: its page could not be checked for a loop that never ends ({why}). Make its scripts shorter or less deeply nested, then file it again."
    ))
}

/// The hidden subcommand of `agency` that runs the check.
pub const CHILD_COMMAND: &str = "page-check";

/// The most bytes the child reads: a page of [`limits::HTML`] characters of up to 4 bytes each, the most the parent
/// sends.
const MOST_BYTES: u64 = (limits::HTML as u64) * 4;

/// How the MCP server checks a page.
#[derive(Clone, Debug)]
pub struct PageCheck {
    run: Run,
    limit: Duration,
}

#[derive(Clone, Debug)]
enum Run {
    /// `agency page-check` of this program, or `None` when the program's path could not be read.
    Isolated(Option<PathBuf>),
    /// On the caller's stack: for the tests of what the server does with an outcome.
    #[cfg(test)]
    InProcess,
}

impl PageCheck {
    /// The check in a process of this program (`agency page-check`).
    pub fn of_this_program() -> Self {
        Self::isolated(std::env::current_exe().ok())
    }

    /// The check in a process of `program`, which has the subcommand `page-check`.
    pub fn isolated(program: Option<PathBuf>) -> Self {
        Self {
            run: Run::Isolated(program),
            limit: TIME_LIMIT,
        }
    }

    /// The same check, with another time limit.
    pub fn with_limit(self, limit: Duration) -> Self {
        Self { limit, ..self }
    }

    #[cfg(test)]
    pub(crate) fn in_process() -> Self {
        Self {
            run: Run::InProcess,
            limit: TIME_LIMIT,
        }
    }

    /// What the check says of `html`.
    pub async fn outcome(&self, html: &str) -> Outcome {
        let found = match &self.run {
            Run::Isolated(None) => Err(NotChecked::CouldNotStart),
            Run::Isolated(Some(program)) => in_child(program, html, self.limit).await,
            #[cfg(test)]
            Run::InProcess => Ok(check(html)),
        };
        match found {
            Ok(findings) if findings.is_empty() => Outcome::Clean,
            Ok(findings) => Outcome::Found(findings),
            Err(why) => Outcome::NotChecked(why),
        }
    }
}

async fn in_child(
    program: &PathBuf,
    html: &str,
    limit: Duration,
) -> Result<Vec<Finding>, NotChecked> {
    let mut child = tokio::process::Command::new(program)
        .arg(CHILD_COMMAND)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|_| NotChecked::CouldNotStart)?;
    let (Some(mut input), Some(mut output)) = (child.stdin.take(), child.stdout.take()) else {
        return Err(NotChecked::CouldNotStart);
    };
    let page = html.as_bytes().to_vec();
    // The page's end closes the child's input (`input` is dropped with the write), and its answer is read meanwhile, so
    // that neither waits on a full pipe. A child that ends early fails the write or answers nothing that parses.
    let exchange = async move {
        let writing = async move { input.write_all(&page).await };
        let mut answer = Vec::new();
        let (written, read) = tokio::join!(writing, output.read_to_end(&mut answer));
        let _ended = child.wait().await;
        written.and(read).map(|_| answer)
    };
    let answer = tokio::time::timeout(limit, exchange)
        .await
        .map_err(|_| NotChecked::TookTooLong)?
        .map_err(|_| NotChecked::Failed)?;
    serde_json::from_slice(&answer).map_err(|_| NotChecked::Failed)
}

/// `agency page-check`: checks the page on standard input on a stack of [`STACK`] and writes the findings as one JSON
/// array. Returns the process's exit code: 0 with the array written, 1 otherwise. It writes nothing else anywhere, and
/// no core file when it crashes.
pub fn run_child() -> i32 {
    if forbid_core_dumps().is_err() {
        return 1;
    }
    let mut page = String::new();
    if std::io::stdin()
        .take(MOST_BYTES)
        .read_to_string(&mut page)
        .is_err()
    {
        return 1;
    }
    let checked = std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || check(&page))
        .map(|thread| thread.join());
    let Ok(Ok(findings)) = checked else {
        return 1;
    };
    let Ok(answer) = serde_json::to_vec(&findings) else {
        return 1;
    };
    let mut output = std::io::stdout().lock();
    match output.write_all(&answer).and_then(|()| output.flush()) {
        Ok(()) => 0,
        Err(_) => 1,
    }
}

/// Keeps a crash of the check from writing the process's memory, the page in it, to a core file or a crash collector:
/// a page that runs the parser out of stack ends the process with a signal that dumps core where the system allows it.
#[cfg(unix)]
fn forbid_core_dumps() -> std::io::Result<()> {
    use rustix::process::{setrlimit, Resource, Rlimit};
    setrlimit(
        Resource::Core,
        Rlimit {
            current: Some(0),
            maximum: Some(0),
        },
    )?;
    // A core_pattern that pipes to a collector (systemd-coredump, apport) is not held by RLIMIT_CORE; a process that is
    // not dumpable is dumped by none.
    #[cfg(target_os = "linux")]
    rustix::process::set_dumpable_behavior(rustix::process::DumpableBehavior::NotDumpable)?;
    Ok(())
}

#[cfg(not(unix))]
fn forbid_core_dumps() -> std::io::Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_a_page_with_findings_or_unchecked_and_files_a_clean_one() {
        assert_eq!(refusal(&Outcome::Clean), None);
        let found = vec![Finding::EndlessLoop { line: 4, column: 5 }];
        let said = refusal(&Outcome::Found(found)).unwrap();
        assert!(
            said.contains("line 4, column 5: this loop never ends"),
            "{said}"
        );
        for (why, says) in [
            (NotChecked::TookTooLong, "took longer than 5 seconds"),
            (NotChecked::Failed, "ran out of room"),
            (NotChecked::CouldNotStart, "could not start"),
        ] {
            let said = refusal(&Outcome::NotChecked(why)).unwrap();
            assert!(
                said.starts_with("The request was not filed: its page could not be checked"),
                "{said}"
            );
            assert!(said.contains(says), "{said}");
        }
    }
}
