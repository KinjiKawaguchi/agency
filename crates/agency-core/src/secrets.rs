//! Whether a text an agent writes looks as if it holds a secret (agency#1947). The node holds back an agent message
//! that does, before it leaves the team, and the node that takes one refuses it; a team's runtime holds back an answer
//! to a member's message by the same rule (`talkReply`'s `held`). The cases every implementation passes are
//! `testdata/secret-texts.json`, so that the rule here and a runtime's cannot drift apart. The node's rule is never
//! looser than the harness's (`looksSecret` in scrum-harness `src/talk/secrets.ts`), since an agent message leaves
//! the team: it gives that rule's answers, and holds one more place a key is kept (`agent-keys/`).
//!
//! What is held:
//! - the marker patterns ([`markers`]: private key blocks, tokens of GitHub, Anthropic, AWS and Slack, a JSON web
//!   token, an AWS secret key next to its name), read on the text with its breaks taken out ([`without_breaks`]), so
//!   that a token split over lines, spaced out or broken with invisible characters is read whole again;
//! - a bearer token, and a key of Agency (the 32-byte Ed25519 seed as padded standard base64, or as 64 hex characters)
//!   next to a word that names a key, read on the text as written ([`named`]);
//! - a key of Agency's shape anywhere in the text without its breaks, when the text also names a place such a key is
//!   kept, and a long run of base64 or hex ([`runs`]).
//!
//! The node holds more than the harness, and these hold once it does too (AgencyRed's classes for agency#2006): every
//! reading is also made of the text in NFKC with the characters that show nothing taken out and the letters that
//! look Latin read as Latin ([`lookalikes`]), and of the text with its escapes undone ([`unhide`]), once with each escape
//! that stands for no character kept as written and once with it taken out; the marker tokens
//! are also read with the punctuation between their groups taken out, and with any sign between their groups
//! skipped ([`markers`]); a Basic authorization and a URL's user and password are held ([`named`]); and so is a value that looks like a
//! credential right after a name of one, such as `password:` or `SERVICE_TOKEN=` ([`generic`]), and a marker token written in hex, base32 or base64
//! ([`encoded`]).
//!
//! The rule is a tripwire, not the gate: a secret written backwards, encoded with no marker in it, far from its name, or split over two
//! messages passes it. A letter with a mark on it (an accent, a line under it) is not read as the plain letter, and an
//! escape of a kind not named here (`\U0000XXXX`, `\x{…}`, an octal one, `%uXXXX`), or one cut in two by another
//! put inside it, is not read as what it stands for.
//! The gate is that an agent message is held and refused whole, and that the agent's frame tells it
//! that what it writes leaves the team.
//!
//! A word character is an ASCII letter, digit or `_`, as `\b` is without Unicode; white space and the ends of a line
//! are those of JavaScript's `\s`, which a runtime's rule may be written with, and a gap that is counted ("at most
//! 12", "at most 20") is counted as JavaScript counts it, in UTF-16 units.

mod encoded;
mod generic;
mod lookalikes;
mod markers;
mod named;
mod runs;
mod unhide;

/// Whether `text` looks as if it holds a secret: as it was written or with its escapes undone (an escape that stands
/// for no character kept as written, and taken out), and each of those as written or once what hides a secret is
/// undone ([`unhide`]). Every further reading only adds what the first holds, so the rule is never looser than the
/// harness's.
pub fn looks_secret(text: &str) -> bool {
    let decoded = unhide::unescaped(text);
    let dropped = unhide::unescaped_dropping(text);
    [text, decoded.as_str(), dropped.as_str()]
        .iter()
        .any(|reading| holds_secret(reading) || holds_secret(&unhide::shown(reading)))
}

/// What one reading of the text holds: the harness's rule, the marker tokens with the separators between their groups
/// taken out, and a Basic authorization.
fn holds_secret(text: &str) -> bool {
    let bare = without_breaks(text);
    markers::any(&bare)
        || markers::any_squeezed(text)
        || markers::any_loose(text)
        || named::has_url_credentials(text)
        || named::has_bearer_token(text)
        || named::has_basic_credentials(text)
        || named::has_named_key(text)
        || generic::has_named_value(text)
        || encoded::holds_encoded_marker(text)
        || runs::names_a_kept_key(&bare)
        || runs::is_long_token(text)
}

/// The text with its whitespace and the characters that show nothing (control characters, zero-width, joiners,
/// bidirectional marks, the soft hyphen) taken out.
fn without_breaks(text: &str) -> String {
    text.chars().filter(|char| !is_break(*char)).collect()
}

/// White space as JavaScript's `\s` reads it, or a character that shows nothing: a control character (`Cc`) among them.
fn is_break(char: char) -> bool {
    is_space(char)
        || matches!(
            char,
            '\u{0}'..='\u{1f}'
                | '\u{7f}'..='\u{9f}'
                | '\u{ad}'
                | '\u{34f}'
                | '\u{180e}'
                | '\u{200b}'..='\u{200f}'
                | '\u{202a}'..='\u{202e}'
                | '\u{2060}'..='\u{2064}'
                | '\u{2066}'..='\u{2069}'
                | '\u{feff}'
        )
}

/// White space as JavaScript's `\s` reads it: not quite `char::is_whitespace`, which has U+0085 and not U+FEFF.
fn is_space(char: char) -> bool {
    matches!(
        char,
        '\t' | '\n' | '\u{0b}' | '\u{0c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// A character of padded standard base64, but `=`.
fn is_base64(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'+' || byte == b'/'
}

/// Whether a word starts or ends at `at`: the characters on either side are not both word characters or both not.
fn is_word_edge(bytes: &[u8], at: usize) -> bool {
    let before = at > 0 && is_word(bytes[at - 1]);
    before != bytes.get(at).copied().is_some_and(is_word)
}

/// Where the run of `set` that starts at `from` ends.
fn run_end(bytes: &[u8], from: usize, set: impl Fn(u8) -> bool) -> usize {
    from + bytes[from.min(bytes.len())..]
        .iter()
        .take_while(|byte| set(**byte))
        .count()
}

/// Whether `bytes` from `at` start with `word`, any case.
fn starts_with_any_case(bytes: &[u8], at: usize, word: &str) -> bool {
    bytes
        .get(at..at + word.len())
        .is_some_and(|part| part.eq_ignore_ascii_case(word.as_bytes()))
}

/// Whether `bytes` hold `word` anywhere, any case.
fn holds_any_case(bytes: &[u8], word: &str) -> bool {
    (0..bytes.len()).any(|at| starts_with_any_case(bytes, at, word))
}

/// Where a gap that starts at `from` may end: after none of the characters, or after each character while every one is
/// `may_be` and the gap is at most `most` long, the shortest first. A gap is as long as JavaScript counts it, in UTF-16
/// units, so that a character outside the Basic Multilingual Plane counts twice.
fn gap_ends(
    text: &str,
    from: usize,
    most: usize,
    may_be: fn(char) -> bool,
) -> impl Iterator<Item = usize> + '_ {
    let rest = text.get(from..).unwrap_or_default();
    let ends = rest
        .char_indices()
        .scan(0, |units, (at, char)| {
            *units += char.len_utf16();
            Some((*units, at, char))
        })
        .take_while(move |(units, _, char)| *units <= most && may_be(*char))
        .map(move |(_, at, char)| from + at + char.len_utf8());
    std::iter::once(from).chain(ends)
}

#[cfg(test)]
mod tests;
