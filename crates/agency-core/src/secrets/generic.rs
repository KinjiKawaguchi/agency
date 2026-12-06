//! A value next to a generic name of a credential: `password: …`, `api_key=…`, `export SERVICE_TOKEN=…`, `the token
//! is …`. Held when the value looks like one: no space, and at least [`LEAST`] ASCII letters and digits, a letter
//! and a digit among them, so that `token: <redacted>`, `password=$DB_PASSWORD` and `the secret is out` pass.
use super::{is_space, starts_with_any_case};

/// The names of a credential, as the last part of a longer name: `token`, `SERVICE_TOKEN`, `authToken` and `api-token`
/// end in one; `tokens` and `token_count` do not.
const NAMES: &[&str] = &[
    "password",
    "passwd",
    "passphrase",
    "pwd",
    "secret",
    "token",
    "credential",
    "credentials",
    "apikey",
    "api_key",
    "api-key",
    "accesskey",
    "access_key",
    "access-key",
    "secretkey",
    "secret_key",
    "secret-key",
    "privatekey",
    "private_key",
    "private-key",
];

/// The fewest ASCII letters and digits of a value: the signs between them do not count, so that `false|\1#` passes.
const LEAST: usize = 8;

const QUOTES: &[u8] = b"\"'`";

/// Whether `text` gives a value that looks like a credential right after a name of one.
pub(super) fn has_named_value(text: &str) -> bool {
    let bytes = text.as_bytes();
    (0..bytes.len()).any(|at| {
        NAMES.iter().any(|name| {
            starts_with_any_case(bytes, at, name)
                && starts_a_name_part(bytes, at)
                && value_after(text, at + name.len()).is_some_and(looks_like_a_value)
        })
    })
}

/// Whether a part of a name starts at `at`: at the start of the text, after a character that is no ASCII letter or digit
/// (`SERVICE_TOKEN`, `api-token`), or at a capital (`authToken`, `DBPASSWORD`), so that only a name in small letters
/// (`mypassword`) does not part.
fn starts_a_name_part(bytes: &[u8], at: usize) -> bool {
    let Some(before) = at.checked_sub(1).map(|before| bytes[before]) else {
        return true;
    };
    !before.is_ascii_alphanumeric() || bytes[at].is_ascii_uppercase()
}

/// The value given after a name that ends at `end`: a closing quote may follow the name, then `:`, `:=`, `=` or ` is `
/// (a comparison, `==`, gives none), then the value up to the next space or quote, without an opening quote.
fn value_after(text: &str, end: usize) -> Option<&str> {
    let bytes = text.as_bytes();
    let mut at = end + usize::from(bytes.get(end).is_some_and(|byte| QUOTES.contains(byte)));
    let spaced = skip_spaces(text, at);
    let is_spaced = spaced > at;
    at = spaced;
    at = match bytes.get(at) {
        Some(b':') => at + 1 + usize::from(bytes.get(at + 1) == Some(&b'=')),
        Some(b'=') if bytes.get(at + 1) != Some(&b'=') => at + 1,
        _ if is_spaced
            && starts_with_any_case(bytes, at, "is")
            && skip_spaces(text, at + 2) > at + 2 =>
        {
            at + 2
        }
        _ => return None,
    };
    at = skip_spaces(text, at);
    at += usize::from(bytes.get(at).is_some_and(|byte| QUOTES.contains(byte)));
    let rest = text.get(at..)?;
    let value_end = rest
        .find(|char: char| is_space(char) || (char.is_ascii() && QUOTES.contains(&(char as u8))))
        .unwrap_or(rest.len());
    Some(&rest[..value_end])
}

/// Where the white space that starts at `from` ends.
fn skip_spaces(text: &str, from: usize) -> usize {
    let rest = text.get(from..).unwrap_or_default();
    from + rest.len() - rest.trim_start_matches(is_space).len()
}

/// Whether a value looks like a credential: [`LEAST`] ASCII letters and digits or more, a letter and a digit among
/// them.
fn looks_like_a_value(value: &str) -> bool {
    value.bytes().filter(u8::is_ascii_alphanumeric).count() >= LEAST
        && value.bytes().any(|byte| byte.is_ascii_alphabetic())
        && value.bytes().any(|byte| byte.is_ascii_digit())
}
