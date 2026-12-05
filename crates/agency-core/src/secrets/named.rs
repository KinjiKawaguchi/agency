//! What is read on the text as it was written, with its word boundaries: a bearer token, and a key of Agency next to a
//! word that names a key. Words run together would make these match prose, so they are never read without breaks.
use super::{gap_ends, is_base64, is_space, is_word_edge, run_end, starts_with_any_case};

/// The words that name a key, any case, each with what may stand between its two words.
const KEY_WORDS: [&[&str]; 4] = [
    &["seed"],
    &["secret"],
    &["private", "key"],
    &["signing", "key"],
];

/// What between such a word and a key's shape says that the string is a digest, any case.
const DIGEST_WORDS: [&str; 4] = ["digest", "hash", "integrity", "checksum"];

/// `bearer` where a word starts (any case), white space, and a run of at least 20 characters of a token that has one
/// a phrase never has: a digit, or one of `._~+/=`. A long hyphenated phrase is words, not a token. As a search goes,
/// the next `bearer` is looked for after the token found.
pub(super) fn has_bearer_token(text: &str) -> bool {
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
    let is_token = |byte: u8| byte.is_ascii_alphanumeric() || b"._~+/=-".contains(&byte);
    (from..bytes.len()).find_map(|at| {
        if !(is_word_edge(bytes, at) && starts_with_any_case(bytes, at, "bearer")) {
            return None;
        }
        let token = gap_ends(text, at + 6, usize::MAX, is_space).last()?;
        let end = run_end(bytes, token, is_token);
        (token > at + 6 && end - token >= 20).then(|| (&bytes[token..end], end))
    })
}

/// `basic` where a word starts (any case), white space, and at least 12 characters of base64 (and up to two `=`) that
/// are no word of prose: they have a digit or one of `+/=`, or decode to a user and a password, with a `:` between.
/// "basic configuration" is let through.
pub(super) fn has_basic_credentials(text: &str) -> bool {
    let bytes = text.as_bytes();
    (0..bytes.len()).any(|at| {
        if !(is_word_edge(bytes, at) && starts_with_any_case(bytes, at, "basic")) {
            return false;
        }
        let Some(token) = gap_ends(text, at + 5, usize::MAX, is_space).last() else {
            return false;
        };
        let end = run_end(bytes, token, is_base64);
        let padded = end
            + bytes[end..]
                .iter()
                .take(2)
                .take_while(|byte| **byte == b'=')
                .count();
        let is_token = bytes[token..padded]
            .iter()
            .any(|byte| byte.is_ascii_digit() || b"+/=".contains(byte));
        token > at + 5
            && end - token >= 12
            && (is_token || decoded_base64(&bytes[token..end]).contains(&b':'))
    })
}

/// A URL with a user and a password: a scheme (a letter, then letters, digits, `+`, `.` or `-`), `://`, a user, `:`, a
/// password of at least one character, and `@`, none of them white space, `/`, `?`, `#` or `@`. A URL with a user and
/// no password (`ssh://git@host`) is let through, and so is one whose user and password are both example words
/// ([`EXAMPLE_USERS`], [`EXAMPLE_PASSWORDS`]: `user:pass`, `foo:bar`), as a setup is explained with.
pub(super) fn has_url_credentials(text: &str) -> bool {
    let bytes = text.as_bytes();
    let is_scheme = |byte: &u8| byte.is_ascii_alphanumeric() || b"+.-".contains(byte);
    (0..bytes.len())
        .filter(|at| bytes[*at..].starts_with(b"://"))
        .any(|at| {
            let scheme = bytes[..at]
                .iter()
                .rev()
                .take_while(|byte| is_scheme(byte))
                .count();
            let has_scheme = bytes[at - scheme..at].iter().any(u8::is_ascii_alphabetic);
            let rest = &text[at + 3..];
            let userinfo = rest
                .split(|char: char| char.is_whitespace() || "/?#@".contains(char))
                .next()
                .unwrap_or_default();
            let has_password = userinfo.split_once(':').is_some_and(|(user, password)| {
                !password.is_empty() && !is_example(user, password)
            });
            has_scheme && has_password && rest[userinfo.len()..].starts_with('@')
        })
}

/// The users of a URL an example is written with: none, a placeholder, or a name examples use.
const EXAMPLE_USERS: [&str; 13] = [
    "", "user", "username", "name", "a", "x", "foo", "me", "root", "admin", "alice", "bob", "test",
];

/// The passwords of a URL an example is written with: a placeholder, or a word examples use.
const EXAMPLE_PASSWORDS: [&str; 13] = [
    "pass", "password", "passwd", "pw", "secret", "b", "x", "bar", "foobar", "root", "admin",
    "test", "changeme",
];

/// Whether a URL's user and password are both example words.
fn is_example(user: &str, password: &str) -> bool {
    EXAMPLE_USERS.contains(&user) && EXAMPLE_PASSWORDS.contains(&password)
}

/// Standard base64 decoded, with no padding and the bits that make no whole byte dropped.
fn decoded_base64(encoded: &[u8]) -> Vec<u8> {
    let value = |byte: u8| match byte {
        b'A'..=b'Z' => byte - b'A',
        b'a'..=b'z' => byte - b'a' + 26,
        b'0'..=b'9' => byte - b'0' + 52,
        b'+' => 62,
        _ => 63,
    };
    let (bytes, _, _) = encoded.iter().fold(
        (Vec::new(), 0u32, 0u32),
        |(mut bytes, bits, count), byte| {
            let (bits, count) = ((bits << 6) | u32::from(value(*byte)), count + 6);
            match count >= 8 {
                true => {
                    bytes.push((bits >> (count - 8)) as u8);
                    (bytes, bits & ((1 << (count - 8)) - 1), count - 8)
                }
                false => (bytes, bits, count),
            }
        },
    );
    bytes
}

/// Where a key of Agency's shape that starts at `start` ends: 43 characters of base64 and `=`.
fn base64_key_at(bytes: &[u8], start: usize) -> Option<usize> {
    let key = bytes.get(start..start + 44)?;
    (key[..43].iter().all(|byte| is_base64(*byte)) && key[43] == b'=').then_some(start + 44)
}

/// Where a key of Agency as 64 hex characters that starts at `start` ends, a word starting and ending around it.
fn hex_key_at(bytes: &[u8], start: usize) -> Option<usize> {
    let key = bytes.get(start..start + 64)?;
    let is_key = is_word_edge(bytes, start)
        && key.iter().all(u8::is_ascii_hexdigit)
        && is_word_edge(bytes, start + 64);
    is_key.then_some(start + 64)
}

/// A word that names a key (`seed`, `secret`, `private key`, `signing key`, any case, as a word), then at most 20
/// characters on its line, the fewest that can be, then a key of Agency: 43 characters of base64 and `=`, or 64 hex
/// characters as a word. One whose characters between name a digest is not held. As a search goes, the next is
/// looked for after the key found, the two shapes each on their own.
pub(super) fn has_named_key(text: &str) -> bool {
    [base64_key_at, hex_key_at].into_iter().any(|key_at| {
        let mut from = 0;
        while let Some((gap, end)) = next_named_key(text, from, key_at) {
            if !names_digest(gap) {
                return true;
            }
            from = end;
        }
        false
    })
}

/// The next named key at or after `from`: the characters between the word and the key, and where the key ends.
fn next_named_key(
    text: &str,
    from: usize,
    key_at: fn(&[u8], usize) -> Option<usize>,
) -> Option<(&[u8], usize)> {
    let bytes = text.as_bytes();
    (from..bytes.len()).find_map(|at| {
        let word = key_word_end(bytes, at)?;
        gap_ends(text, word, 20, |char| char != '\n')
            .find_map(|start| key_at(bytes, start).map(|end| (&bytes[word..start], end)))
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
                let is_joined =
                    place > 0 && bytes.get(from).is_some_and(|byte| b" _-".contains(byte));
                let from = if is_joined { from + 1 } else { from };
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
