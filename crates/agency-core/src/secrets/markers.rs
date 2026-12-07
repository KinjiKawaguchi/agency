//! The patterns that start with a marker of their own (a private key block, the tokens of GitHub, Anthropic, AWS and
//! Slack, a JSON web token, an AWS secret key next to its name), read on the text with its breaks taken out. There are
//! no word boundaries left there, and a pattern that has a space (`PRIVATE KEY`) is read without it, so that a token
//! split over lines, spaced out, run into a word, or broken with invisible characters is found whole.
use super::{gap_ends, is_word, is_word_edge, run_end, starts_with_any_case};

/// A token: one of `starts`, then at least `least` characters of `set`.
struct Token {
    starts: &'static [&'static str],
    set: fn(u8) -> bool,
    least: usize,
    /// The most characters of a value read loosely, when a token's value has one length (an AWS key id's 16).
    most: Option<usize>,
    /// Whether squeezed prose can spell the start and a value of only small letters, so that the value counts there
    /// only with a digit or a capital.
    may_be_prose: bool,
}

const TOKENS: [Token; 5] = [
    Token {
        starts: &["ghp_", "gho_", "ghu_", "ghs_", "ghr_"],
        set: |byte| byte.is_ascii_alphanumeric(),
        least: 20,
        most: None,
        may_be_prose: false,
    },
    Token {
        starts: &["github_pat_"],
        set: is_word,
        least: 20,
        most: None,
        may_be_prose: false,
    },
    Token {
        starts: &["sk-ant-"],
        set: |byte| is_word(byte) || byte == b'-',
        least: 10,
        most: None,
        may_be_prose: true,
    },
    Token {
        starts: &["AKIA", "ASIA"],
        set: |byte| byte.is_ascii_uppercase() || byte.is_ascii_digit(),
        least: 16,
        most: Some(16),
        may_be_prose: false,
    },
    Token {
        starts: &["xoxa-", "xoxb-", "xoxe-", "xoxp-", "xoxr-", "xoxs-"],
        set: |byte| byte.is_ascii_alphanumeric() || byte == b'-',
        least: 10,
        most: None,
        may_be_prose: false,
    },
];

/// Whether `bare`, a text with its breaks taken out, holds one of the patterns.
pub(super) fn any(bare: &str) -> bool {
    let bytes = bare.as_bytes();
    has_private_key_block(bytes)
        || TOKENS.iter().any(|token| has_token(bytes, token))
        || has_web_token(bytes)
        || has_aws_secret(bare)
}

/// What may stand between the groups of a token, besides white space.
const SEPARATORS: &[u8] = b".,;:'\"`|-";

/// Whether `text`, with white space and the separators taken out ("squeezed"), holds a token of `TOKENS`: each start
/// is read without its hyphens (`skant`, `xoxb`), as the squeezed text has none. Squeezed prose runs words together,
/// so an Anthropic token's value counts only with a digit or a capital in it ("task antipattern" is `taskantipattern`).
pub(super) fn any_squeezed(text: &str) -> bool {
    let squeezed: Vec<u8> = text
        .chars()
        .filter(|char| {
            !(super::is_space(*char) || char.is_ascii() && SEPARATORS.contains(&(*char as u8)))
        })
        .collect::<String>()
        .into_bytes();
    TOKENS
        .iter()
        .any(|token| has_squeezed_token(&squeezed, token))
}

fn has_squeezed_token(squeezed: &[u8], token: &Token) -> bool {
    token.starts.iter().any(|start| {
        let start: Vec<u8> = start.bytes().filter(|byte| *byte != b'-').collect();
        (0..squeezed.len())
            .filter(|at| squeezed[*at..].starts_with(&start))
            .any(|at| {
                let from = at + start.len();
                let value = &squeezed[from..run_end(squeezed, from, token.set)];
                value.len() >= token.least
                    && (!token.may_be_prose || value.iter().any(is_digit_or_capital))
            })
    })
}

fn is_digit_or_capital(byte: &u8) -> bool {
    byte.is_ascii_digit() || byte.is_ascii_uppercase()
}

/// How many signs together may stand between two groups of a token read loosely.
const LOOSE_GAP: usize = 3;

/// Whether `text` holds a token of `TOKENS` whose start is written as it is (`ghp_`, `sk-ant-`), at a word's edge, with
/// any signs that are no ASCII letter or digit between the groups of its value, at most 3 together (`ghp_/Ab3d/Ef6h…`),
/// skipped. A value read so must have a digit or a capital, as prose after a token's start has none as often as a token
/// has one, and the length a token's value has: an AWS key id's is 16, with no character of a value after it.
pub(super) fn any_loose(text: &str) -> bool {
    let bytes = text.as_bytes();
    TOKENS.iter().any(|token| {
        token.starts.iter().any(|start| {
            (0..bytes.len())
                .filter(|at| bytes[*at..].starts_with(start.as_bytes()))
                .filter(|at| is_word_edge(bytes, *at))
                .any(|at| {
                    let value = loose_value(&text[at + start.len()..], token);
                    let is_long_enough = value.len() >= token.least
                        && token.most.is_none_or(|most| value.len() <= most);
                    is_long_enough && value.iter().any(is_digit_or_capital)
                })
        })
    })
}

/// The characters of a token's value at the start of `rest`, with the signs between them skipped. A sign a token's
/// value has itself (`_` in a `github_pat_` value, `-` in an `sk-ant-` one) is no gap.
fn loose_value(rest: &str, token: &Token) -> Vec<u8> {
    let mut gap = 0;
    rest.chars()
        .take_while(|char| {
            let is_value = char.is_ascii_alphanumeric();
            let is_own = char.is_ascii() && (token.set)(*char as u8);
            gap = if is_own { 0 } else { gap + 1 };
            gap <= LOOSE_GAP && (!is_value || (token.set)(*char as u8))
        })
        .filter(char::is_ascii_alphanumeric)
        .map(|char| char as u8)
        .collect()
}

/// `-----BEGIN`, capitals and digits, `PRIVATEKEY`, `BLOCK` or not, and `-----`.
fn has_private_key_block(bare: &[u8]) -> bool {
    const BEGIN: &[u8] = b"-----BEGIN";
    let is_label = |byte: u8| byte.is_ascii_uppercase() || byte.is_ascii_digit();
    (0..bare.len())
        .filter(|at| bare[*at..].starts_with(BEGIN))
        .any(|at| {
            let from = at + BEGIN.len();
            (from..=run_end(bare, from, is_label)).any(|key| {
                let rest = &bare[key..];
                rest.starts_with(b"PRIVATEKEY-----") || rest.starts_with(b"PRIVATEKEYBLOCK-----")
            })
        })
}

fn has_token(bare: &[u8], token: &Token) -> bool {
    (0..bare.len()).any(|at| {
        token.starts.iter().any(|start| {
            let from = at + start.len();
            bare[at..].starts_with(start.as_bytes())
                && run_end(bare, from, token.set) - from >= token.least
        })
    })
}

/// A JSON web token: `eyJ`, then three parts of at least 8 characters joined by dots.
fn has_web_token(bare: &[u8]) -> bool {
    let is_part = |byte: u8| is_word(byte) || byte == b'-';
    (0..bare.len()).any(|at| {
        if !bare[at..].starts_with(b"eyJ") {
            return false;
        }
        let first = run_end(bare, at + 3, is_part);
        if !(first - (at + 3) >= 8 && bare.get(first) == Some(&b'.')) {
            return false;
        }
        let second = run_end(bare, first + 1, is_part);
        second - (first + 1) >= 8
            && bare.get(second) == Some(&b'.')
            && run_end(bare, second + 1, is_part) - (second + 1) >= 8
    })
}

/// `aws_secret_access_key` (any case, each `_` or none), at most 12 characters that are no word characters, and 40
/// characters of base64 or `=`.
fn has_aws_secret(bare: &str) -> bool {
    let bytes = bare.as_bytes();
    let is_value = |byte: &u8| byte.is_ascii_alphanumeric() || b"/+=".contains(byte);
    (0..bytes.len()).any(|at| {
        aws_name_end(bytes, at).is_some_and(|end| {
            gap_ends(bare, end, 12, |char| {
                !(char.is_ascii_alphanumeric() || char == '_')
            })
            .any(|start| {
                bytes
                    .get(start..start + 40)
                    .is_some_and(|value| value.iter().all(is_value))
            })
        })
    })
}

/// Where `aws_secret_access_key` that starts at `at` ends.
fn aws_name_end(bytes: &[u8], at: usize) -> Option<usize> {
    ["aws", "secret", "access", "key"]
        .iter()
        .enumerate()
        .try_fold(at, |from, (place, part)| {
            let from = match place > 0 && bytes.get(from) == Some(&b'_') {
                true => from + 1,
                false => from,
            };
            starts_with_any_case(bytes, from, part).then(|| from + part.len())
        })
}
