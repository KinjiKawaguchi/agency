//! The `[y/N]` questions of the CLI. An answer is taken only when it is typed at a terminal: from a pipe or a file, any
//! process of this OS user could answer for the person (`echo y | agency device-add`), so the question is answered no and
//! the command says why. A pseudo-terminal still gets past this; where a signature needs more, the root key's presence
//! check is the boundary.
use std::io::{BufRead, IsTerminal, Write};

/// Asks `question` and says whether the person typed `y` at a terminal.
pub fn confirm(question: &str) -> bool {
    print!("{question} [y/N] ");
    let _ = std::io::stdout().flush();
    let is_terminal = std::io::stdin().is_terminal();
    if !is_terminal {
        println!();
        println!("  Not done: this answer is taken only when it is typed at a terminal.");
        return false;
    }
    let mut answer = String::new();
    let is_read = std::io::stdin().lock().read_line(&mut answer).is_ok();
    is_yes(is_terminal, is_read.then_some(answer.as_str()))
}

/// Whether an answer approves: typed at a terminal, and `y`.
pub fn is_yes(is_terminal: bool, answer: Option<&str>) -> bool {
    is_terminal && answer.is_some_and(|line| line.trim().eq_ignore_ascii_case("y"))
}

#[cfg(test)]
mod tests {
    use super::is_yes;

    #[test]
    fn only_a_y_typed_at_a_terminal_approves() {
        assert!(is_yes(true, Some("y\n")));
        assert!(is_yes(true, Some(" Y ")));
        assert!(!is_yes(true, Some("n\n")));
        assert!(!is_yes(true, Some("")));
        assert!(!is_yes(true, None));
    }

    #[test]
    fn a_y_from_a_pipe_approves_nothing() {
        assert!(!is_yes(false, Some("y\n")));
        assert!(!is_yes(false, None));
    }
}
