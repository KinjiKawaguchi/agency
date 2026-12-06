//! A marker token written in hex, base32 or base64: each run of the characters of those is decoded, and the marker
//! patterns are read on what it decodes to. No run is too short to read: the shortest marker token needs more than
//! 20 encoded characters, so a short one holds nothing. A secret with no marker in it, encoded, passes (a password
//! as base64): telling it from any other encoded data would hold that too.
use super::{markers, without_breaks};

/// Whether a run of hex, base32 or base64 in `text`, as written or without its breaks (encoded data is often wrapped
/// over lines), decodes to a text that holds a marker token.
pub(super) fn holds_encoded_marker(text: &str) -> bool {
    let bare = without_breaks(text);
    [text, bare.as_str()].iter().any(|reading| {
        runs(reading.as_bytes())
            .flat_map(decodings)
            .any(|decoded| markers::any(&without_breaks(&String::from_utf8_lossy(&decoded))))
    })
}

/// The runs of characters of base64, standard or URL-safe, the padding left out.
fn runs(bytes: &[u8]) -> impl Iterator<Item = &[u8]> {
    bytes.split(|byte| !is_encoded(*byte))
}

fn is_encoded(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/' | b'-' | b'_')
}

/// What `run` decodes to: as hex when every character is one, as base32 (any case) when every character is one, and as
/// base64.
fn decodings(run: &[u8]) -> impl Iterator<Item = Vec<u8>> {
    let is_hex = run.iter().all(u8::is_ascii_hexdigit);
    let is_base32 = run
        .iter()
        .all(|byte| byte.is_ascii_alphabetic() || (b'2'..=b'7').contains(byte));
    let hex = is_hex.then(|| decoded(run, 4, hex_value));
    let base32 = is_base32.then(|| decoded(run, 5, base32_value));
    [hex, base32, Some(decoded(run, 6, base64_value))]
        .into_iter()
        .flatten()
}

fn hex_value(byte: u8) -> u8 {
    match byte {
        b'0'..=b'9' => byte - b'0',
        _ => byte.to_ascii_lowercase() - b'a' + 10,
    }
}

fn base32_value(byte: u8) -> u8 {
    match byte {
        b'2'..=b'7' => byte - b'2' + 26,
        _ => byte.to_ascii_uppercase() - b'A',
    }
}

/// A character of base64, standard (`+`, `/`) or URL-safe (`-`, `_`).
fn base64_value(byte: u8) -> u8 {
    match byte {
        b'A'..=b'Z' => byte - b'A',
        b'a'..=b'z' => byte - b'a' + 26,
        b'0'..=b'9' => byte - b'0' + 52,
        b'+' | b'-' => 62,
        _ => 63,
    }
}

/// `encoded` read `width` bits a character by `value`, with the bits that make no whole byte dropped. The bits already
/// made into a byte stay above `count`: a byte takes only the eight below it, and a shift past 32 bits drops the oldest.
fn decoded(encoded: &[u8], width: u32, value: impl Fn(u8) -> u8) -> Vec<u8> {
    let (bytes, _, _) = encoded.iter().fold(
        (Vec::new(), 0u32, 0u32),
        |(mut bytes, bits, count), byte| {
            let (bits, count) = ((bits << width) | u32::from(value(*byte)), count + width);
            match count >= 8 {
                true => {
                    bytes.push((bits >> (count - 8)) as u8);
                    (bytes, bits, count - 8)
                }
                false => (bytes, bits, count),
            }
        },
    );
    bytes
}

/// Standard base64 decoded, with no padding and the bits that make no whole byte dropped.
pub(super) fn decoded_base64(encoded: &[u8]) -> Vec<u8> {
    decoded(encoded, 6, base64_value)
}
