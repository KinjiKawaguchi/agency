//! The last line of a conversation: its newest entry's words as the one short line a row of the list shows
//! (docs/protocol.md, "The list of conversations"). The node makes it, so that a client never cuts or folds words itself.
use agency_proto::org::printable;

/// The most characters of a last line, `…` included.
pub(super) const MOST_CHARACTERS: usize = 160;

/// The first line of `text` that has anything on it, with each run of white space folded to one space, made printable
/// (as a label is), and cut to `MOST_CHARACTERS` characters with `…` as the last when it was cut. `None` when no line has
/// anything on it.
pub(super) fn last_line(text: &str) -> Option<String> {
    let first = text.lines().find(|line| !line.trim().is_empty())?;
    let folded = first.split_whitespace().collect::<Vec<_>>().join(" ");
    let shown = printable(&folded);
    Some(cut(&shown))
}

fn cut(line: &str) -> String {
    if line.chars().count() <= MOST_CHARACTERS {
        return line.to_owned();
    }
    let kept: String = line.chars().take(MOST_CHARACTERS - 1).collect();
    format!("{kept}…")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_line_is_given_whole() {
        assert_eq!(last_line("Fixed it.").as_deref(), Some("Fixed it."));
    }

    #[test]
    fn only_the_first_line_with_words_is_given() {
        assert_eq!(
            last_line("\n  \nThe review is done.\nTwo findings follow.").as_deref(),
            Some("The review is done.")
        );
    }

    #[test]
    fn white_space_is_folded_to_single_spaces() {
        assert_eq!(last_line("a \t b\u{3000}c   d").as_deref(), Some("a b c d"));
    }

    #[test]
    fn a_text_with_nothing_on_a_line_has_no_last_line() {
        assert_eq!(last_line(""), None);
        assert_eq!(last_line(" \n\t\n "), None);
    }

    #[test]
    fn a_long_line_is_cut_to_the_limit_with_an_ellipsis_as_the_last_character() {
        let exactly = "a".repeat(MOST_CHARACTERS);
        assert_eq!(last_line(&exactly), Some(exactly));
        let one_more = "a".repeat(MOST_CHARACTERS + 1);
        let cut = last_line(&one_more).unwrap();
        assert_eq!(cut.chars().count(), MOST_CHARACTERS);
        assert!(cut.ends_with('…'));
        assert_eq!(
            cut.chars().filter(|c| *c == 'a').count(),
            MOST_CHARACTERS - 1
        );
    }

    #[test]
    fn the_limit_counts_characters_not_bytes() {
        let japanese = "あ".repeat(MOST_CHARACTERS);
        assert_eq!(last_line(&japanese), Some(japanese));
        let longer = "あ".repeat(MOST_CHARACTERS + 5);
        assert_eq!(last_line(&longer).unwrap().chars().count(), MOST_CHARACTERS);
    }

    #[test]
    fn a_character_that_hides_how_a_line_reads_becomes_a_question_mark() {
        assert_eq!(last_line("safe\u{202e}evil").as_deref(), Some("safe?evil"));
        assert_eq!(last_line("tab\u{7}bell").as_deref(), Some("tab?bell"));
    }
}
