//! How a secret is written so that it does not look like one, undone before the rule reads the text again: letters of
//! another width or form (NFKC), characters that show nothing, letters of another script that look Latin, and
//! escapes (percent-encoding, `\u`, `\x`, HTML character references). The rule reads the text as written too, so that undoing these never lets through what the text
//! as written holds.
use unicode_normalization::UnicodeNormalization;

/// The text in NFKC, with every character that shows nothing taken out, and each letter that looks Latin read as the
/// Latin letter.
pub(super) fn shown(text: &str) -> String {
    text.nfkc()
        .filter(|char| !is_ignorable(*char))
        .map(|char| super::lookalikes::latin(char).unwrap_or(char))
        .collect()
}

/// The text with its escapes undone: percent-decoding until the text no longer changes, at most three times (`%255F`
/// is `_`), then `\uXXXX`, `\xXX` and an HTML character reference once each.
pub(super) fn unescaped(text: &str) -> String {
    let decoded = (0..3).fold(text.to_owned(), |text, _| percent_decoded(&text));
    escapes_decoded(&decoded)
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

/// The text with each `\uXXXX` (a pair of them for a character outside the Basic Multilingual Plane), `\xXX` and HTML
/// character reference read as the character it stands for. An escape that stands for no character stays as written.
fn escapes_decoded(text: &str) -> String {
    let mut decoded = String::with_capacity(text.len());
    let mut at = 0;
    while let Some(char) = text[at..].chars().next() {
        let (char, length) = escape_at(&text[at..]).unwrap_or((char, char.len_utf8()));
        decoded.push(char);
        at += length;
    }
    decoded
}

/// The character the escape that `rest` starts with stands for, and how long the escape is.
fn escape_at(rest: &str) -> Option<(char, usize)> {
    if rest.starts_with("\\u") {
        return unicode_escape(rest);
    }
    if let Some(hex) = rest.strip_prefix("\\x") {
        return Some((char::from(hex_value(hex.get(..2)?)? as u8), 4));
    }
    let name = rest.strip_prefix('&')?;
    let end = name.find(';')?;
    let char = match name[..end].strip_prefix('#') {
        Some(number) => character_reference(number)?,
        None => {
            ENTITIES
                .iter()
                .find(|(entity, _)| *entity == &name[..end])?
                .1
        }
    };
    Some((char, end + 2))
}

/// `\uXXXX`, or two of them for a surrogate pair.
fn unicode_escape(rest: &str) -> Option<(char, usize)> {
    let unit = hex_value(rest.get(2..6)?)?;
    if !(0xd800..0xdc00).contains(&unit) {
        return Some((char::from_u32(unit)?, 6));
    }
    let low = hex_value(rest.get(6..12)?.strip_prefix("\\u")?)?;
    let pair = (0xdc00..0xe000)
        .contains(&low)
        .then(|| 0x10000 + ((unit - 0xd800) << 10) + (low - 0xdc00))?;
    Some((char::from_u32(pair)?, 12))
}

/// `#` and decimal digits, or `#x` and hex digits, as the character they number.
fn character_reference(number: &str) -> Option<char> {
    let value = match number.strip_prefix(['x', 'X']) {
        Some(hex) => hex_value(hex)?,
        None if !number.is_empty()
            && number.len() <= 7
            && number.bytes().all(|byte| byte.is_ascii_digit()) =>
        {
            number.parse().ok()?
        }
        None => return None,
    };
    char::from_u32(value)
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

/// The text with each run of `%` and two hex digits read once as the bytes they stand for, when those are UTF-8; a run
/// that is not (`%FF`) stays as it was written, as JavaScript's `decodeURIComponent` refuses it.
pub(super) fn percent_decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded = String::with_capacity(text.len());
    let mut at = 0;
    while at < bytes.len() {
        let end = escapes_end(bytes, at);
        let run: Vec<u8> = (at..end)
            .step_by(3)
            .map(|escape| escaped_byte(bytes, escape))
            .collect();
        let next = match String::from_utf8(run) {
            Ok(run) if end > at => {
                decoded.push_str(&run);
                end
            }
            _ if end > at => {
                decoded.push_str(&text[at..end]);
                end
            }
            _ => {
                let char = text[at..].chars().next().unwrap_or_default();
                decoded.push(char);
                at + char.len_utf8()
            }
        };
        at = next;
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
