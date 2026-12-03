//! Whether a text an agent writes looks as if it holds a secret (agency#1947). The node holds back an agent message
//! that does, before it leaves the team, and the node that takes one refuses it; a team's runtime holds back an answer
//! to a member's message by the same rule (`talkReply`'s `held`). The cases every implementation passes are
//! `testdata/secret-texts.json`, so that the rule here and a runtime's cannot drift apart.
//!
//! The patterns are the ones that are a secret as good as always, so that a text is not held for nothing: private key
//! blocks, tokens of GitHub, Anthropic, AWS and Slack, a JSON web token, a bearer token, an AWS secret key next to its
//! name, and a key of Agency. A key of Agency on disk is one line, the 32-byte Ed25519 seed as padded standard base64
//! (44 characters ending in `=`); a public key has the same shape and is in every definition, so a bare line of that
//! shape is held only when the text also names a place such a key is kept, or the word that names a key stands next to
//! it. A 64-hex string is a digest and never held.
//!
//! A word character is an ASCII letter, digit or `_`, as `\b` is without Unicode; white space and the ends of a line
//! are those of JavaScript's `\s` and `m` flag, which a runtime's rule may be written with, and a gap that is counted
//! ("at most 12", "at most 20") is counted as JavaScript counts it, in UTF-16 units.

/// A token: one of `starts` where a word starts, then characters of `set`.
struct Token {
    starts: &'static [&'static str],
    set: fn(u8) -> bool,
    /// At least this many characters of `set`, or exactly this many when `is_exact`.
    least: usize,
    is_exact: bool,
    /// Whether a word ends where the characters of `set` end.
    ends_word: bool,
}

const TOKENS: [Token; 5] = [
    Token {
        starts: &["ghp_", "gho_", "ghu_", "ghs_", "ghr_"],
        set: is_alphanumeric,
        least: 20,
        is_exact: false,
        ends_word: true,
    },
    Token {
        starts: &["github_pat_"],
        set: is_word,
        least: 20,
        is_exact: false,
        ends_word: true,
    },
    Token {
        starts: &["sk-ant-"],
        set: is_word_or_dash,
        least: 10,
        is_exact: false,
        ends_word: false,
    },
    Token {
        starts: &["AKIA", "ASIA"],
        set: is_upper_or_digit,
        least: 16,
        is_exact: true,
        ends_word: true,
    },
    Token {
        starts: &["xoxa-", "xoxb-", "xoxe-", "xoxp-", "xoxr-", "xoxs-"],
        set: is_alphanumeric_or_dash,
        least: 10,
        is_exact: false,
        ends_word: false,
    },
];

/// The places where Agency keeps a private key, any case.
const KEY_PLACES: [&str; 7] = [
    "account.key",
    "cli-device.key",
    "root-keys/",
    "sequencer-keys/",
    "agent-keys/",
    "find-generic-password",
    "keychain",
];

/// The words that name a key, any case, each with what may stand between its two words.
const KEY_WORDS: [&[&str]; 4] = [
    &["seed"],
    &["secret"],
    &["private", "key"],
    &["signing", "key"],
];

/// What between such a word and a string of a key's shape says that the string is a digest, any case.
const DIGEST_WORDS: [&str; 4] = ["digest", "hash", "integrity", "checksum"];

/// Whether `text` looks as if it holds a secret.
pub fn looks_secret(text: &str) -> bool {
    let bytes = text.as_bytes();
    has_private_key_block(bytes)
        || TOKENS.iter().any(|token| has_token(bytes, token))
        || has_web_token(bytes)
        || has_aws_secret(text)
        || has_bearer_token(text)
        || has_named_key(text)
        || (has_bare_key_line(text) && names_key_place(text))
}

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn is_alphanumeric(byte: u8) -> bool {
    byte.is_ascii_alphanumeric()
}

fn is_word_or_dash(byte: u8) -> bool {
    is_word(byte) || byte == b'-'
}

fn is_alphanumeric_or_dash(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'-'
}

fn is_upper_or_digit(byte: u8) -> bool {
    byte.is_ascii_uppercase() || byte.is_ascii_digit()
}

/// A character of padded standard base64, but `=`.
fn is_base64(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'+' || byte == b'/'
}

/// A character a bearer token is written in.
fn is_token_character(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"._~+/=-".contains(&byte)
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

/// The ends of a line, as JavaScript's `m` flag reads them.
const LINE_ENDS: [char; 4] = ['\n', '\r', '\u{2028}', '\u{2029}'];

/// Whether a word starts or ends at `at`: the characters on either side are not both word characters or both not.
fn is_word_edge(bytes: &[u8], at: usize) -> bool {
    let before = at > 0 && is_word(bytes[at - 1]);
    before != bytes.get(at).copied().is_some_and(is_word)
}

/// Where the run of `set` that starts at `from` ends.
fn run_end(bytes: &[u8], from: usize, set: fn(u8) -> bool) -> usize {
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

/// A `-----BEGIN … PRIVATE KEY-----` line, with ` BLOCK` before its end or not.
fn has_private_key_block(bytes: &[u8]) -> bool {
    const BEGIN: &[u8] = b"-----BEGIN ";
    let is_label = |byte: u8| is_upper_or_digit(byte) || byte == b' ';
    (0..bytes.len())
        .filter(|at| bytes[*at..].starts_with(BEGIN))
        .any(|at| {
            let from = at + BEGIN.len();
            (from..=run_end(bytes, from, is_label)).any(|key| {
                let rest = &bytes[key..];
                rest.starts_with(b"PRIVATE KEY-----") || rest.starts_with(b"PRIVATE KEY BLOCK-----")
            })
        })
}

fn has_token(bytes: &[u8], token: &Token) -> bool {
    (0..bytes.len()).any(|at| {
        is_word_edge(bytes, at)
            && token.starts.iter().any(|start| {
                bytes[at..].starts_with(start.as_bytes()) && token.follows(bytes, at + start.len())
            })
    })
}

impl Token {
    /// Whether the characters from `from` are this token's.
    fn follows(&self, bytes: &[u8], from: usize) -> bool {
        if self.is_exact {
            let end = from + self.least;
            return bytes
                .get(from..end)
                .is_some_and(|part| part.iter().all(|byte| (self.set)(*byte)))
                && is_word_edge(bytes, end);
        }
        let end = run_end(bytes, from, self.set);
        end - from >= self.least && (!self.ends_word || is_word_edge(bytes, end))
    }
}

/// A JSON web token: `eyJ` where a word starts, then three parts of at least 8 characters joined by dots.
fn has_web_token(bytes: &[u8]) -> bool {
    (0..bytes.len()).any(|at| {
        if !(is_word_edge(bytes, at) && bytes[at..].starts_with(b"eyJ")) {
            return false;
        }
        let first = run_end(bytes, at + 3, is_word_or_dash);
        let is_part = |from: usize, end: usize| end - from >= 8;
        if !(is_part(at + 3, first) && bytes.get(first) == Some(&b'.')) {
            return false;
        }
        let second = run_end(bytes, first + 1, is_word_or_dash);
        is_part(first + 1, second)
            && bytes.get(second) == Some(&b'.')
            && is_part(second + 1, run_end(bytes, second + 1, is_word_or_dash))
    })
}

/// `aws_secret_access_key` (any case, each `_` or none) as a word, then at most 12 characters that are no word
/// characters, then 40 characters of base64 or `=` that end where a word starts or ends.
fn has_aws_secret(text: &str) -> bool {
    let bytes = text.as_bytes();
    (0..bytes.len()).any(|at| {
        is_word_edge(bytes, at)
            && aws_name_end(bytes, at)
                .is_some_and(|end| is_word_edge(bytes, end) && aws_value_follows(text, end))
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

fn aws_value_follows(text: &str, from: usize) -> bool {
    let bytes = text.as_bytes();
    let is_value = |byte: u8| is_base64(byte) || byte == b'=';
    gap_ends(text, from, 12, |char| {
        !(char.is_ascii_alphanumeric() || char == '_')
    })
    .any(|start| {
        let end = start + 40;
        bytes
            .get(start..end)
            .is_some_and(|value| value.iter().all(|byte| is_value(*byte)))
            && is_word_edge(bytes, end)
    })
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

/// `bearer` where a word starts (any case), white space, and a run of at least 20 characters of a token that has one
/// a phrase never has: a digit, or one of `._~+/=`. A long hyphenated phrase is words, not a token. As a search goes,
/// the next `bearer` is looked for after the token found.
fn has_bearer_token(text: &str) -> bool {
    let mut from = 0;
    while let Some((token, end)) = next_bearer(text, from) {
        if token
            .iter()
            .any(|byte| byte.is_ascii_digit() || b"._~+/=".contains(byte))
        {
            return true;
        }
        from = end;
    }
    false
}

/// The next bearer token at or after `from`, and where it ends.
fn next_bearer(text: &str, from: usize) -> Option<(&[u8], usize)> {
    let bytes = text.as_bytes();
    (from..bytes.len()).find_map(|at| {
        if !(is_word_edge(bytes, at) && starts_with_any_case(bytes, at, "bearer")) {
            return None;
        }
        let token = gap_ends(text, at + 6, usize::MAX, is_space).last()?;
        let end = run_end(bytes, token, is_token_character);
        (token > at + 6 && end - token >= 20).then(|| (&bytes[token..end], end))
    })
}

/// A word that names a key (`seed`, `secret`, `private key`, `signing key`, any case, as a word), then at most 20
/// characters on its line, the fewest that can be, then a key of Agency's shape: 43 characters of base64 and `=`. One
/// whose characters between name a digest is not held. As a search goes, the next is looked for after the key found.
fn has_named_key(text: &str) -> bool {
    let mut from = 0;
    while let Some((gap, end)) = next_named_key(text, from) {
        if !names_digest(gap) {
            return true;
        }
        from = end;
    }
    false
}

/// The next named key at or after `from`: the characters between the word and the key, and where the key ends.
fn next_named_key(text: &str, from: usize) -> Option<(&[u8], usize)> {
    let bytes = text.as_bytes();
    (from..bytes.len()).find_map(|at| {
        let word = key_word_end(bytes, at)?;
        let key = gap_ends(text, word, 20, |char| char != '\n').find(|start| {
            bytes
                .get(*start..start + 44)
                .is_some_and(|key| key[..43].iter().all(|byte| is_base64(*byte)) && key[43] == b'=')
        })?;
        Some((&bytes[word..key], key + 44))
    })
}

/// Where a word that names a key, starting at `at` as a word, ends.
fn key_word_end(bytes: &[u8], at: usize) -> Option<usize> {
    if !is_word_edge(bytes, at) {
        return None;
    }
    KEY_WORDS.iter().find_map(|parts| {
        let end = parts
            .iter()
            .enumerate()
            .try_fold(at, |from, (place, part)| {
                let from =
                    match place > 0 && bytes.get(from).is_some_and(|byte| b" _-".contains(byte)) {
                        true => from + 1,
                        false => from,
                    };
                starts_with_any_case(bytes, from, part).then(|| from + part.len())
            })?;
        is_word_edge(bytes, end).then_some(end)
    })
}

/// Whether `gap` says the string after it is a digest: `sha` and three digits, or a word for a digest, any case.
fn names_digest(gap: &[u8]) -> bool {
    let has_sha = (0..gap.len()).any(|at| {
        starts_with_any_case(gap, at, "sha")
            && gap
                .get(at + 3..at + 6)
                .is_some_and(|digits| digits.iter().all(u8::is_ascii_digit))
    });
    has_sha
        || (0..gap.len()).any(|at| {
            DIGEST_WORDS
                .iter()
                .any(|word| starts_with_any_case(gap, at, word))
        })
}

/// A line that is a key of Agency's shape and nothing else but white space.
fn has_bare_key_line(text: &str) -> bool {
    text.split(LINE_ENDS).any(|line| {
        let key = line.trim_matches(is_space);
        let bytes = key.as_bytes();
        bytes.len() == 44 && bytes[..43].iter().all(|byte| is_base64(*byte)) && bytes[43] == b'='
    })
}

fn names_key_place(text: &str) -> bool {
    let bytes = text.as_bytes();
    (0..bytes.len()).any(|at| {
        KEY_PLACES
            .iter()
            .any(|place| starts_with_any_case(bytes, at, place))
    })
}

#[cfg(test)]
mod tests;
