//! The fold that compares two labels for "the same to a reader" (agency#2024): a label that an agent's unit key writes
//! must not pass for a person, a seat, an external party, another agent or a reserved word.
//!
//! The fold is a closed table, so that every node folds the same on every release: it reads no Unicode data of the
//! platform (not even its case mapping). `testdata/vectors.json` (`labelFold`) pins the table and the folds it makes.
//! Widening the table is a change of docs/protocol.md and of the capability `agentUnitKeys`.

/// Characters that look like an ASCII letter, and the letter they fold to: Cyrillic, Greek and Latin look-alikes,
/// each capital and small form listed.
pub const LOOKALIKES: [(char, char); 65] = [
    // Cyrillic capitals.
    ('А', 'a'),
    ('В', 'b'),
    ('Е', 'e'),
    ('К', 'k'),
    ('М', 'm'),
    ('Н', 'h'),
    ('О', 'o'),
    ('Р', 'p'),
    ('С', 'c'),
    ('Т', 't'),
    ('Х', 'x'),
    ('У', 'y'),
    ('І', 'l'),
    ('Ј', 'j'),
    ('Ѕ', 's'),
    ('Ԛ', 'q'),
    ('Ԝ', 'w'),
    // Cyrillic small letters.
    ('а', 'a'),
    ('в', 'b'),
    ('е', 'e'),
    ('к', 'k'),
    ('м', 'm'),
    ('н', 'h'),
    ('о', 'o'),
    ('р', 'p'),
    ('с', 'c'),
    ('т', 't'),
    ('х', 'x'),
    ('у', 'y'),
    ('і', 'i'),
    ('ј', 'j'),
    ('ѕ', 's'),
    ('ԛ', 'q'),
    ('ԝ', 'w'),
    ('ԁ', 'd'),
    ('ӏ', 'l'),
    // Greek capitals.
    ('Α', 'a'),
    ('Β', 'b'),
    ('Ε', 'e'),
    ('Ζ', 'z'),
    ('Η', 'h'),
    ('Ι', 'l'),
    ('Κ', 'k'),
    ('Μ', 'm'),
    ('Ν', 'n'),
    ('Ο', 'o'),
    ('Ρ', 'p'),
    ('Τ', 't'),
    ('Υ', 'y'),
    ('Χ', 'x'),
    // Greek small letters.
    ('α', 'a'),
    ('β', 'b'),
    ('ε', 'e'),
    ('ι', 'i'),
    ('κ', 'k'),
    ('ν', 'v'),
    ('ο', 'o'),
    ('ρ', 'p'),
    ('τ', 't'),
    ('υ', 'u'),
    ('χ', 'x'),
    // Latin.
    ('ı', 'i'),
    ('ɡ', 'g'),
    ('ӧ', 'o'),
    ('ᴀ', 'a'),
];

/// Spaces that are not ASCII: they are dropped, as ASCII spaces are.
pub const SPACES: [char; 17] = [
    '\u{00A0}', '\u{1680}', '\u{2000}', '\u{2001}', '\u{2002}', '\u{2003}', '\u{2004}', '\u{2005}',
    '\u{2006}', '\u{2007}', '\u{2008}', '\u{2009}', '\u{200A}', '\u{202F}', '\u{205F}', '\u{3000}',
    '\u{FEFF}',
];

fn fold_char(c: char) -> Option<char> {
    if let Some((_, folded)) = LOOKALIKES.iter().find(|(from, _)| *from == c) {
        return Some(*folded);
    }
    match c {
        'I' | '1' => Some('l'),
        '0' | 'O' => Some('o'),
        'A'..='Z' => Some(c.to_ascii_lowercase()),
        'a'..='z' | '2'..='9' => Some(c),
        // The full-width forms of ASCII (U+FF01 to U+FF5E) fold as the ASCII character they are the width of.
        '\u{FF01}'..='\u{FF5E}' => char::from_u32(u32::from(c) - 0xFEE0).and_then(fold_char),
        // Combining marks, ASCII spaces and punctuation, and the spaces of `SPACES`.
        '\u{0300}'..='\u{036F}' => None,
        _ if c.is_ascii() || SPACES.contains(&c) => None,
        _ => Some(c),
    }
}

/// The fold of `label`: what two labels must differ in to be told apart.
pub fn fold(label: &str) -> String {
    label.chars().filter_map(fold_char).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_maps_each_character_once_to_an_ascii_letter() {
        for (index, (from, to)) in LOOKALIKES.iter().enumerate() {
            assert!(to.is_ascii_lowercase(), "{from} folds to {to}");
            assert!(!from.is_ascii(), "{from} is ASCII");
            assert!(
                LOOKALIKES[..index].iter().all(|(seen, _)| seen != from),
                "{from} is listed twice"
            );
        }
    }

    #[test]
    fn labels_that_pass_for_one_another_fold_alike() {
        let same = [
            ("Owner", "0wner"),
            ("Owner", "Оwner"),
            ("root", "R00T"),
            ("root", "ｒｏｏｔ"),
            ("Scout 2", "scout-2"),
            ("alice", "AIice"),
            ("alice", "аlice"),
            ("Bob", "Bоb"),
        ];
        for (one, other) in same {
            assert_eq!(fold(one), fold(other), "{one} / {other}");
        }
    }

    #[test]
    fn the_full_width_forms_of_ascii_fold_as_the_ascii_they_are_the_width_of() {
        for (wide, folded) in [
            ("Ｉ", "l"),
            ("１", "l"),
            ("０", "o"),
            ("Ｏ", "o"),
            ("Ａ", "a"),
            ("ｚ", "z"),
            ("９", "9"),
            ("！", ""),
            ("～", ""),
        ] {
            assert_eq!(fold(wide), folded, "{wide}");
        }
        assert_eq!(fold("\u{FF00}"), "\u{FF00}", "just before the block");
        assert_eq!(fold("\u{FF5F}"), "\u{FF5F}", "just after the block");
    }

    #[test]
    fn every_ascii_letter_and_digit_keeps_a_folded_form() {
        assert_eq!(
            fold("ABCDEFGHIJKLMNOPQRSTUVWXYZ"),
            "abcdefghljklmnopqrstuvwxyz"
        );
        assert_eq!(
            fold("abcdefghijklmnopqrstuvwxyz"),
            "abcdefghijklmnopqrstuvwxyz"
        );
        assert_eq!(fold("0123456789"), "ol23456789");
    }

    #[test]
    fn labels_that_differ_fold_apart() {
        assert_ne!(fold("scout"), fold("scouts"));
        assert_ne!(fold("Scout 2"), fold("Scout 3"));
        assert_ne!(fold("日本語"), fold("日本"));
        assert_eq!(fold("   "), "");
    }

    #[test]
    fn a_space_that_is_not_ascii_and_a_combining_mark_are_dropped() {
        assert_eq!(fold("a\u{00A0}b\u{0301}c"), "abc");

        assert_eq!(fold("a\u{0300}b\u{036F}c"), "abc", "both ends of the block");
        assert_eq!(
            fold("a\u{02FF}b\u{0370}"),
            "a\u{02FF}b\u{0370}",
            "next to the block"
        );
        for space in SPACES {
            assert_eq!(
                fold(&format!("a{space}b")),
                "ab",
                "U+{:04X}",
                u32::from(space)
            );
        }
    }
}
