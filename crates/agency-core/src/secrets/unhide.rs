//! How a secret is written so that it does not look like one, undone before the rule reads the text again: letters of
//! another width or form (NFKC), characters that show nothing, and percent-encoding. The rule reads the text as written too, so that undoing these never lets through what the text
//! as written holds.
use unicode_normalization::UnicodeNormalization;

/// The text in NFKC, with every character that shows nothing taken out.
pub(super) fn shown(text: &str) -> String {
    text.nfkc().filter(|char| !is_ignorable(*char)).collect()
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
