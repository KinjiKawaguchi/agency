//! Runs of characters that are a key or a token by their length and their letters: a key of Agency's shape in a text
//! that names a place such a key is kept, and a long run of base64 or hex anywhere.
use super::{holds_any_case, is_base64, is_break};

/// The places where Agency keeps a private key, any case. `agent-keys/` is the node's own (agent keys, agency#1167),
/// which the harness's rule does not name: the node's rule holds one more text than the harness's, never one fewer.
const KEY_PLACES: [&str; 7] = [
    "account.key",
    "cli-device.key",
    "root-keys/",
    "sequencer-keys/",
    "agent-keys/",
    "find-generic-password",
    "keychain",
];

/// How long a run of base64 is held at, and a run of hex.
const LONG_RUN: usize = 48;
const LONG_HEX: usize = 96;
/// How long a piece split from others by breaks is joined to them at.
const PIECE: usize = 8;

/// Whether `bare`, a text with its breaks taken out, holds a key of Agency's shape (43 characters of base64 and `=`,
/// or 64 hex characters) and names a place such a key is kept.
pub(super) fn names_a_kept_key(bare: &str) -> bool {
    let bytes = bare.as_bytes();
    let has_shape = longest_runs(bytes, is_base64)
        .any(|(start, end)| end - start >= 43 && bytes.get(end) == Some(&b'='))
        || longest_runs(bytes, |byte| byte.is_ascii_hexdigit())
            .any(|(start, end)| end - start >= 64);
    has_shape && KEY_PLACES.iter().any(|place| holds_any_case(bytes, place))
}

/// Each run of `set` as long as it goes, as where it starts and where it ends.
fn longest_runs<'a>(
    bytes: &'a [u8],
    set: impl Fn(u8) -> bool + 'a,
) -> impl Iterator<Item = (usize, usize)> + 'a {
    let mut at = 0;
    std::iter::from_fn(move || {
        while at < bytes.len() && !set(bytes[at]) {
            at += 1;
        }
        let start = at;
        while at < bytes.len() && set(bytes[at]) {
            at += 1;
        }
        (at > start).then_some((start, at))
    })
}

/// What a long run is written in: base64 of either alphabet.
fn is_run_character(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"+/_-".contains(&byte)
}

/// A digit, a capital and a small letter, and at most three `/`: a token, where a path has more slashes and a word
/// or a name has no digit and no capital together.
fn has_all_classes(run: &[u8]) -> bool {
    run.iter().any(u8::is_ascii_digit)
        && run.iter().any(u8::is_ascii_lowercase)
        && run.iter().any(u8::is_ascii_uppercase)
        && run.iter().filter(|byte| **byte == b'/').count() <= 3
}

fn has_long_hex(bytes: &[u8]) -> bool {
    longest_runs(bytes, |byte| byte.is_ascii_hexdigit()).any(|(start, end)| end - start >= LONG_HEX)
}

/// What a lock file writes, and only that: an integrity string of exactly the form of `sha256-` (43 characters and
/// `=`), `sha384-` (64 characters) or `sha512-` (86 characters and `==`).
fn is_integrity(run: &[u8]) -> bool {
    [
        ("sha256-", 43, "="),
        ("sha384-", 64, ""),
        ("sha512-", 86, "=="),
    ]
    .iter()
    .any(|(prefix, length, padding)| {
        let body = prefix.len()..prefix.len() + length;
        run.len() == body.end + padding.len()
            && run.starts_with(prefix.as_bytes())
            && run[body.clone()].iter().all(|byte| is_base64(*byte))
            && run[body.end..] == *padding.as_bytes()
    })
}

/// A long run of base64 or hex in `text`: 96 hex characters or more; or 48 characters or more of base64 (with up to
/// two `=` after them) that have every class and are no integrity string; or the same of pieces of at least 8
/// characters that breaks split, joined again.
pub(super) fn is_long_token(text: &str) -> bool {
    let bytes = text.as_bytes();
    let is_long_run = longest_runs(bytes, is_run_character).any(|(start, end)| {
        let padded = end
            + bytes[end..]
                .iter()
                .take(2)
                .take_while(|byte| **byte == b'=')
                .count();
        let run = &bytes[start..padded];
        end - start >= LONG_RUN && has_all_classes(run) && !is_integrity(run)
    });
    has_long_hex(bytes)
        || is_long_run
        || joined_pieces(text)
            .iter()
            .any(|run| has_long_hex(run) || (run.len() >= LONG_RUN && has_all_classes(run)))
}

/// Whether a piece between breaks could be a part of a token: at least 8 characters of base64, and up to two `=`.
fn is_piece(piece: &str) -> bool {
    let body = piece.trim_end_matches('=');
    piece.len() - body.len() <= 2 && body.len() >= PIECE && body.bytes().all(is_run_character)
}

/// The pieces between breaks that could each be a part of a token, joined: one for each stretch of two or more.
fn joined_pieces(text: &str) -> Vec<Vec<u8>> {
    let pieces: Vec<&str> = text
        .split(is_break)
        .filter(|piece| !piece.is_empty())
        .collect();
    pieces
        .split(|piece| !is_piece(piece))
        .filter(|stretch| stretch.len() >= 2)
        .map(|stretch| stretch.concat().into_bytes())
        .collect()
}
