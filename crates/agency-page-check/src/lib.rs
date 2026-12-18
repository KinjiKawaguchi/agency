//! The check `ask_owner` runs on a request's page before it files the request (agency#4642): each script the page
//! runs from its own text is parsed (oxc) and a loop that never ends is named by its line and column in the page, so
//! that the author fixes it before the owner draws a page that hangs. It is a lint for the obvious, not a proof that
//! a page ends (`loops`).
//!
//! The check reads text an agent wrote. A script that nests brackets deeper than [`MAX_NESTING`] is refused
//! unparsed, since the parser descends once per level; a long chain of operators with no bracket can still run the
//! parser out of stack, so a caller that reads a page an agent wrote runs [`check`] in a process of its own, with a
//! time limit (agency-node's `page_check`). Nothing the check says holds the page's text: a finding is a kind, a line
//! and a column.
mod loops;
mod scripts;

use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_span::SourceType;
use serde::{Deserialize, Serialize};

/// The deepest a script may nest brackets (`(`, `[`, `{`, counted in its text as written, strings and comments too).
pub const MAX_NESTING: usize = 256;

/// The most findings named of one page: enough to fix, and a bound on the work of placing them.
pub const MOST_FINDINGS: usize = 10;

/// What the check found at a place of the page: the line and the column (both from 1, the column in characters).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Finding {
    /// A loop whose condition is always true and that nothing in it leaves.
    EndlessLoop { line: usize, column: usize },
    /// Brackets nested deeper than [`MAX_NESTING`]: the script was not parsed.
    TooDeep { line: usize, column: usize },
}

/// The findings of `html`, in the order of the page, at most [`MOST_FINDINGS`]. It runs on the caller's stack.
pub fn check(html: &str) -> Vec<Finding> {
    let mut found = Vec::new();
    for script in scripts::scripts(html) {
        let offsets = match too_deep(script.text) {
            Some(at) => vec![(true, at)],
            None => endless_loops(script.text, script.is_module)
                .into_iter()
                .map(|at| (false, at))
                .collect(),
        };
        for (is_deep, at) in offsets {
            if found.len() == MOST_FINDINGS {
                return found;
            }
            let (line, column) = line_and_column(html, script.start + at);
            found.push(if is_deep {
                Finding::TooDeep { line, column }
            } else {
                Finding::EndlessLoop { line, column }
            });
        }
    }
    found
}

/// The byte of the first bracket that opens a level deeper than [`MAX_NESTING`], if one does.
fn too_deep(text: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (at, byte) in text.bytes().enumerate() {
        match byte {
            b'(' | b'[' | b'{' => {
                depth += 1;
                if depth > MAX_NESTING {
                    return Some(at);
                }
            }
            b')' | b']' | b'}' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    None
}

/// The bytes, in `text`, where each loop that never ends starts. A script that does not parse is not checked: the
/// browser refuses it whole, so no loop of it runs.
fn endless_loops(text: &str, is_module: bool) -> Vec<usize> {
    let allocator = Allocator::default();
    let kind = if is_module {
        SourceType::mjs()
    } else {
        SourceType::script()
    };
    let parsed = Parser::new(&allocator, text, kind).parse();
    if !parsed.diagnostics.is_empty() {
        return Vec::new();
    }
    loops::endless_loops(&parsed.program)
        .into_iter()
        .map(|at| at as usize)
        .collect()
}

/// The line and the column (from 1, the column in characters) of the byte `at` of `html`.
fn line_and_column(html: &str, at: usize) -> (usize, usize) {
    let before = &html[..at];
    let line_start = before.rfind('\n').map_or(0, |newline| newline + 1);
    let line = before.bytes().filter(|&byte| byte == b'\n').count() + 1;
    (line, before[line_start..].chars().count() + 1)
}

/// What the agent is told of `findings` when the request is not filed: each place and its kind, never the page's text.
pub fn said_of(findings: &[Finding]) -> String {
    let places: Vec<String> = findings
        .iter()
        .map(|finding| match finding {
            Finding::EndlessLoop { line, column } => format!(
                "line {line}, column {column}: this loop never ends (its condition is always true and nothing in it leaves the loop)"
            ),
            Finding::TooDeep { line, column } => format!(
                "line {line}, column {column}: the script nests brackets deeper than {MAX_NESTING}, so it was not checked"
            ),
        })
        .collect();
    format!(
        "The request was not filed: its page's scripts have {}:\n- {}\nGive each loop a way out (break, return or throw) or a condition that can become false, then file the request again. Lines and columns are the page's (explanation.page.html).",
        if findings.len() == 1 { "a problem" } else { "problems" },
        places.join("\n- ")
    )
}

#[cfg(test)]
mod tests;
