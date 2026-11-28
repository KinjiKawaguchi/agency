//! What a label, an origin and a name may hold, and how text from someone else is made safe to print.
use crate::ids::Id;
use crate::keys::PublicKey;
use std::collections::HashSet;

/// Whether this is a node origin: http or https with a host and port only.
pub fn is_node_origin(raw: &str) -> bool {
    let rest = raw
        .strip_prefix("https://")
        .or_else(|| raw.strip_prefix("http://"));
    rest.is_some_and(|host| {
        !host.is_empty()
            && host.len() <= 253
            && host
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".-:[]".contains(&b))
    })
}

/// A label: 1 to 80 characters, none of them a control character. Every version, old or new, is checked
/// with this rule, so that nodes old and new agree on which versions are valid.
pub fn label_ok(label: &str) -> bool {
    let count = label.chars().count();
    (1..=80).contains(&count) && !label.chars().any(char::is_control)
}

/// A label this node may write into a new version or record now: a `label_ok` one with no character that
/// could reorder or hide how a line reads (`is_hidden_char`). Versions signed before keep their labels.
pub fn label_ok_to_write(label: &str) -> bool {
    label_ok(label) && !label.chars().any(is_hidden_char)
}

/// A control character (Unicode Cc), a line or paragraph separator (U+2028, U+2029), a bidirectional control
/// (U+061C, U+200E, U+200F, U+202A to U+202E, U+2066 to U+2069), or a format character (Cf) that is invisible or
/// changes how a line is laid out: the soft hyphen (U+00AD), the Mongolian vowel separator (U+180E), the word
/// joiner and the invisible and deprecated format characters from U+2060 to U+206F, the zero-width space
/// (U+200B), the byte-order mark (U+FEFF), the interlinear annotation marks (U+FFF9 to U+FFFB) and the language
/// tag (U+E0001). The joiners U+200C and U+200D, which Persian, Indic scripts and emoji need, the emoji tag
/// characters, and the format characters that belong to a script's own text (the Arabic, Syriac and Kaithi
/// number and end-of-verse signs, and the hieroglyph, shorthand and musical format controls) stay: none of them
/// hides or reorders a line. `testdata/label-hidden-chars.json` is the set for every client.
pub fn is_hidden_char(c: char) -> bool {
    const HIDDEN: &[(u32, u32)] = &[
        (0x00AD, 0x00AD),
        (0x061C, 0x061C),
        (0x180E, 0x180E),
        (0x200B, 0x200B),
        (0x200E, 0x200F),
        (0x2028, 0x2029),
        (0x202A, 0x202E),
        (0x2060, 0x206F),
        (0xFEFF, 0xFEFF),
        (0xFFF9, 0xFFFB),
        (0xE0001, 0xE0001),
    ];
    let code = u32::from(c);
    c.is_control()
        || HIDDEN
            .iter()
            .any(|(low, high)| (*low..=*high).contains(&code))
}

/// Text from someone else made safe to print on a terminal or in a prompt: every `is_hidden_char` becomes
/// `?`.
pub fn printable(text: &str) -> String {
    text.chars()
        .map(|c| if is_hidden_char(c) { '?' } else { c })
        .collect()
}

/// Text an agent or a person wrote, with more in it than a name (a request's title, a note, the words of a change), made safe to
/// print on a terminal: `printable`, except that a tab and a line break are the text's own and stay. Each other control
/// character, and each that reorders or hides how a line reads, becomes `?`.
pub fn printable_text(text: &str) -> String {
    text.chars()
        .map(|c| {
            if is_hidden_char(c) && !matches!(c, '\t' | '\n' | '\r') {
                '?'
            } else {
                c
            }
        })
        .collect()
}

pub(crate) fn unique<'a>(ids: impl Iterator<Item = &'a Id>) -> bool {
    let mut seen = HashSet::new();
    ids.into_iter().all(|id| seen.insert(id))
}

pub(super) fn unique_keys<'a>(keys: impl Iterator<Item = &'a PublicKey>) -> bool {
    let mut seen = HashSet::new();
    keys.into_iter().all(|key| seen.insert(key))
}
