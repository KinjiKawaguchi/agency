//! How a secret is written so that it does not look like one, undone before the rule reads the text again: letters of
//! another width or form (NFKC), characters that show nothing, letters of another script that look Latin, and
//! escapes (percent-encoding, `\u`, `\x`, HTML character references). The rule reads the text as written too, so that undoing these never lets through what the text
//! as written holds.
use unicode_normalization::UnicodeNormalization;

/// The text in NFKC, with every character that shows nothing taken out, and each letter that looks Latin read as the
/// Latin letter.
///
/// NFKC is that of `unicode-normalization`, Unicode 18.0. A runtime's NFKC may be of another version, under which a few
/// characters (U+209D to U+209F) have no other form: the two rules can read a text with one of them differently, and the
/// shared cases hold none.
pub(super) fn shown(text: &str) -> String {
    text.nfkc()
        .filter(|char| !is_ignorable(*char))
        .map(|char| super::lookalikes::latin(char).unwrap_or(char))
        .collect()
}

/// The text with its escapes undone, in at most three rounds: each round percent-decodes once, then reads `\uXXXX`,
/// `\u{…}`, `\xXX` and an HTML character reference once each. So an escape written in escapes, of the same kind
/// (`%255F` is `_`) or of another (`&#37;5F`, `\u00255F`), is read as what it stands for, to three levels. An escape
/// that stands for no character stays as written.
pub(super) fn unescaped(text: &str) -> String {
    unescaped_as(text, false)
}

/// [`unescaped`], with each escape that stands for no character (a byte that is no part of a character, a lone
/// surrogate, a point past U+10FFFF) taken out, so that one put among a token's escapes (`%FF`, `\uD800`,
/// `&#xD800;`) does not keep the token from being read whole.
pub(super) fn unescaped_dropping(text: &str) -> String {
    unescaped_as(text, true)
}

fn unescaped_as(text: &str, is_dropping: bool) -> String {
    (0..3).fold(text.to_owned(), |text, _| {
        escapes_decoded(&percent_decoded_as(&text, is_dropping), is_dropping)
    })
}

/// The named HTML character references a separator or a token's start may be written with.
const ENTITIES: [(&str, char); 21] = [
    ("amp", '&'),
    ("lt", '<'),
    ("gt", '>'),
    ("quot", '"'),
    ("apos", '\''),
    ("nbsp", '\u{a0}'),
    ("lowbar", '_'),
    ("UnderBar", '_'),
    ("hyphen", '\u{2010}'),
    ("dash", '\u{2010}'),
    ("minus", '\u{2212}'),
    ("period", '.'),
    ("colon", ':'),
    ("semi", ';'),
    ("comma", ','),
    ("sol", '/'),
    ("bsol", '\\'),
    ("num", '#'),
    ("percnt", '%'),
    ("plus", '+'),
    ("equals", '='),
];

/// The text with each `\uXXXX` (a pair of them for a character outside the Basic Multilingual Plane), `\u{…}`, `\xXX`
/// and HTML character reference read as the character it stands for. An escape that stands for no character stays as
/// written, or is taken out when `is_dropping`. Each step moves on by its first character at least, so the reading ends
/// whatever length an escape is given.
fn escapes_decoded(text: &str, is_dropping: bool) -> String {
    let mut decoded = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let length = match escape_at(rest) {
            Some((Some(char), length)) => {
                decoded.push(char);
                length
            }
            Some((None, length)) if is_dropping => length,
            _ => {
                decoded.push(first);
                first.len_utf8()
            }
        };
        rest = &rest[length.max(first.len_utf8())..];
    }
    decoded
}

/// The escape that `rest` starts with, when it is one: the character it stands for, or none when its value is no
/// character (a surrogate, a point past U+10FFFF), and how long the escape is.
fn escape_at(rest: &str) -> Option<(Option<char>, usize)> {
    if rest.starts_with("\\u") {
        return unicode_escape(rest);
    }
    if let Some(hex) = rest.strip_prefix("\\x") {
        return Some((Some(char::from(hex_value(hex.get(..2)?)? as u8)), 4));
    }
    if let Some(number) = rest.strip_prefix("&#") {
        return numeric_reference(number);
    }
    let name = rest.strip_prefix('&')?;
    let end = name.find(';')?;
    let (_, char) = ENTITIES
        .iter()
        .find(|(entity, _)| *entity == &name[..end])?;
    Some((Some(*char), end + 2))
}

/// `\uXXXX`, two of them for a surrogate pair, or `\u{` and 1 to 6 hex digits and `}`. A high surrogate with no low one
/// after it is an escape of no character, six characters long.
fn unicode_escape(rest: &str) -> Option<(Option<char>, usize)> {
    if let Some(braced) = rest.strip_prefix("\\u{") {
        let end = braced.find('}')?;
        return Some((char::from_u32(hex_value(&braced[..end])?), end + 4));
    }
    let unit = hex_value(rest.get(2..6)?)?;
    if !(0xd800..0xdc00).contains(&unit) {
        return Some((char::from_u32(unit), 6));
    }
    let pair = rest
        .get(6..12)
        .and_then(|next| next.strip_prefix("\\u"))
        .and_then(hex_value)
        .filter(|low| (0xdc00..0xe000).contains(low))
        .and_then(|low| char::from_u32(0x10000 + ((unit - 0xd800) << 10) + (low - 0xdc00)));
    Some(match pair {
        Some(char) => (Some(char), 12),
        None => (None, 6),
    })
}

/// A numeric character reference after its `&#`: decimal digits, or `x` and hex digits, then a `;` or not, as HTML
/// reads one with no `;`. The character it numbers (none when the number is no character), and how long the reference
/// is with its `&#`.
fn numeric_reference(number: &str) -> Option<(Option<char>, usize)> {
    let is_hex = number.starts_with(['x', 'X']);
    let digits = number[usize::from(is_hex)..]
        .bytes()
        .take_while(|byte| match is_hex {
            true => byte.is_ascii_hexdigit(),
            false => byte.is_ascii_digit(),
        })
        .count();
    let end = usize::from(is_hex) + digits;
    let value = reference_value(&number[..end])?;
    let closing = usize::from(number[end..].starts_with(';'));
    Some((char::from_u32(value), end + closing + 2))
}

/// Decimal digits (1 to 7), or `x` and hex digits (1 to 6), as the number they write.
fn reference_value(number: &str) -> Option<u32> {
    match number.strip_prefix(['x', 'X']) {
        Some(hex) => hex_value(hex),
        None if !number.is_empty()
            && number.len() <= 7
            && number.bytes().all(|byte| byte.is_ascii_digit()) =>
        {
            number.parse().ok()
        }
        None => None,
    }
}

/// The value of 1 to 6 hex digits.
fn hex_value(digits: &str) -> Option<u32> {
    let is_hex = !digits.is_empty()
        && digits.len() <= 6
        && digits.bytes().all(|byte| byte.is_ascii_hexdigit());
    is_hex
        .then(|| u32::from_str_radix(digits, 16).ok())
        .flatten()
}

/// A character that shows nothing, read after NFKC: a format character (Unicode 15.0's `Cf`), a
/// `Default_Ignorable_Code_Point`, or a blank that draws nothing (the braille blank). The Hangul fillers U+3164 and
/// U+FFA0 are not named, since NFKC has made them U+1160.
fn is_ignorable(char: char) -> bool {
    matches!(
        char,
        '\u{ad}'
            | '\u{34f}'
            | '\u{600}'..='\u{605}'
            | '\u{61c}'
            | '\u{6dd}'
            | '\u{70f}'
            | '\u{890}'..='\u{891}'
            | '\u{8e2}'
            | '\u{115f}'..='\u{1160}'
            | '\u{17b4}'..='\u{17b5}'
            | '\u{180b}'..='\u{180f}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}'
            | '\u{2800}'
            | '\u{fe00}'..='\u{fe0f}'
            | '\u{feff}'
            | '\u{fff0}'..='\u{fffb}'
            | '\u{110bd}'
            | '\u{110cd}'
            | '\u{13430}'..='\u{1343f}'
            | '\u{1bca0}'..='\u{1bca3}'
            | '\u{1d173}'..='\u{1d17a}'
            | '\u{e0000}'..='\u{e0fff}'
    )
}

/// The text with each escape (`%` and two hex digits) read once as the byte it stands for, where the escapes in a row
/// stand for UTF-8. An escape that is not part of a character (`%FF`, or `%C3` with no byte after it) stays as it was
/// written, as JavaScript's `decodeURIComponent` refuses it; the escapes before and after it are still read. This is one
/// round ([`unescaped`] makes three). An escape starts only at `%` itself: a `%` of another width (U+FF05) starts none,
/// in any round. Each step moves on by its first character at least, so the reading ends.
pub(super) fn percent_decoded(text: &str) -> String {
    percent_decoded_as(text, false)
}

/// [`percent_decoded`], with an escape that is not part of a character taken out when `is_dropping`.
fn percent_decoded_as(text: &str, is_dropping: bool) -> String {
    let mut decoded = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let end = escapes_end(rest.as_bytes(), 0);
        if end > 0 {
            decoded.push_str(&run_decoded(&rest[..end], is_dropping));
        } else {
            decoded.push(first);
        }
        rest = &rest[end.max(first.len_utf8())..];
    }
    decoded
}

/// A run of escapes read as the bytes they stand for: each stretch that is UTF-8 as its characters, and each escape of
/// a byte that is not part of a character as it was written, or taken out when `is_dropping`.
fn run_decoded(run: &str, is_dropping: bool) -> String {
    let escapes = run.as_bytes();
    let run_bytes: Vec<u8> = (0..escapes.len())
        .step_by(3)
        .map(|escape| escaped_byte(escapes, escape))
        .collect();
    let mut decoded = String::with_capacity(run.len());
    let mut byte_at = 0;
    for chunk in run_bytes.utf8_chunks() {
        decoded.push_str(chunk.valid());
        byte_at += chunk.valid().len();
        let invalid = chunk.invalid().len();
        if !is_dropping {
            decoded.push_str(&run[byte_at * 3..(byte_at + invalid) * 3]);
        }
        byte_at += invalid;
    }
    decoded
}

/// Where the run of escapes (`%` and two hex digits) that starts at `at` ends.
fn escapes_end(bytes: &[u8], at: usize) -> usize {
    let mut end = at;
    while bytes.get(end) == Some(&b'%')
        && bytes
            .get(end + 1..end + 3)
            .is_some_and(|hex| hex.iter().all(u8::is_ascii_hexdigit))
    {
        end += 3;
    }
    end
}

/// The byte the escape at `at` stands for.
fn escaped_byte(bytes: &[u8], at: usize) -> u8 {
    let digit = |byte: u8| (byte as char).to_digit(16).unwrap_or_default() as u8;
    digit(bytes[at + 1]) * 16 + digit(bytes[at + 2])
}
