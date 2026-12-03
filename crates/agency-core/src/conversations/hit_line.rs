//! The line of a search hit: the words of the entry that matched, as the one short line a row of the results shows
//! (docs/protocol.md, "The list of conversations"). The node makes it, so that a client never cuts or folds words itself.
use super::last_line::MOST_CHARACTERS;
use agency_proto::org::printable;

/// How many characters of the line stand before the match when the line is cut.
const BEFORE_THE_MATCH: usize = 30;

/// The first line of `text` that holds the match (`lowered` is the query, lowercased; the line is lowercased too), or the
/// first line with anything on it when no one line holds it (a query that spans lines): its white space folded to
/// single spaces, made printable as a label is, and, when it is longer than `MOST_CHARACTERS`, the part of it around the
/// match with `…` where it was cut. `folded_lowered` is the query with its white space folded, lowercased: it finds the
/// match in the folded line.
pub(super) fn line_around(text: &str, lowered: &str, folded_lowered: &str) -> String {
    let line = text
        .lines()
        .find(|line| line.to_lowercase().contains(lowered))
        .or_else(|| text.lines().find(|line| !line.trim().is_empty()))
        .unwrap_or_default();
    let folded = line.split_whitespace().collect::<Vec<_>>().join(" ");
    window(&printable(&folded), folded_lowered)
}

fn window(shown: &str, folded_lowered: &str) -> String {
    let chars: Vec<char> = shown.chars().collect();
    if chars.len() <= MOST_CHARACTERS {
        return shown.to_owned();
    }
    let start = char_index_of(shown, folded_lowered)
        .unwrap_or(0)
        .saturating_sub(BEFORE_THE_MATCH);
    let has_start_cut = start > 0;
    let room = MOST_CHARACTERS - usize::from(has_start_cut);
    let rest = &chars[start..];
    let mut kept: String = if rest.len() <= room {
        rest.iter().collect()
    } else {
        let shown_part: String = rest[..room - 1].iter().collect();
        format!("{shown_part}…")
    };
    if has_start_cut {
        kept.insert(0, '…');
    }
    kept
}

/// The index, in characters of `shown`, where `lowered` first appears in `shown` lowercased. Lowercasing can change the
/// number of characters (a capital İ gives two), so each byte of the lowercased text is mapped back to its character.
fn char_index_of(shown: &str, lowered: &str) -> Option<usize> {
    let mut lowercase = String::new();
    let mut origin: Vec<usize> = Vec::new();
    for (index, character) in shown.chars().enumerate() {
        for lower in character.to_lowercase() {
            lowercase.push(lower);
            origin.extend(std::iter::repeat_n(index, lower.len_utf8()));
        }
    }
    origin.get(lowercase.find(lowered)?).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn around(text: &str, query: &str) -> String {
        let folded = query.split_whitespace().collect::<Vec<_>>().join(" ");
        line_around(text, &query.to_lowercase(), &folded.to_lowercase())
    }

    #[test]
    fn a_short_line_is_given_whole_with_its_white_space_folded() {
        assert_eq!(
            around("The  review\tis done.", "review"),
            "The review is done."
        );
    }

    #[test]
    fn the_line_that_holds_the_match_is_the_one_given() {
        assert_eq!(
            around("First line.\nThe build failed.\nLast.", "BUILD"),
            "The build failed."
        );
    }

    #[test]
    fn a_query_that_spans_lines_gives_the_first_line_with_words() {
        assert_eq!(around("\n  \nfirst\nsecond", "first\nsecond"), "first");
    }

    #[test]
    fn a_long_line_is_cut_around_the_match_with_an_ellipsis_at_each_cut_end() {
        let text = format!("{} needle {}", "a".repeat(200), "b".repeat(200));
        let line = around(&text, "needle");
        assert_eq!(line.chars().count(), MOST_CHARACTERS);
        assert!(line.starts_with('…') && line.ends_with('…'), "{line}");
        assert!(line.contains("needle"), "{line}");
        let before = line.split("needle").next().unwrap().chars().count();
        assert_eq!(before, 1 + BEFORE_THE_MATCH);
    }

    #[test]
    fn a_match_near_the_start_is_cut_at_the_end_only() {
        let text = format!("needle {}", "b".repeat(300));
        let line = around(&text, "needle");
        assert_eq!(line.chars().count(), MOST_CHARACTERS);
        assert!(line.starts_with("needle") && line.ends_with('…'), "{line}");
    }

    #[test]
    fn a_match_near_the_end_is_cut_at_the_start_only() {
        let text = format!("{} needle", "a".repeat(300));
        let line = around(&text, "needle");
        assert!(line.starts_with('…') && line.ends_with("needle"), "{line}");
        assert!(line.chars().count() <= MOST_CHARACTERS);
    }

    #[test]
    fn a_line_of_exactly_the_most_characters_is_not_cut() {
        let text = format!("{}needle", "x".repeat(MOST_CHARACTERS - 6));
        assert_eq!(
            around(&text, "needle"),
            text,
            "the match stands past the margin"
        );
        let longer = "x".repeat(MOST_CHARACTERS + 1);
        assert_eq!(around(&longer, "x").chars().count(), MOST_CHARACTERS);
    }

    #[test]
    fn the_match_is_found_when_lowercasing_changes_the_length_of_what_stands_before_it() {
        let text = format!("{} needle {}", "İ".repeat(150), "b".repeat(100));
        let line = around(&text, "needle");
        assert!(line.contains("needle"), "{line}");
    }

    #[test]
    fn the_words_are_made_printable() {
        assert_eq!(
            around("a\u{202e}b needle", "needle"),
            printable("a\u{202e}b needle")
        );
    }
}
