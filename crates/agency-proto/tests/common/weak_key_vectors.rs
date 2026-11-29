//! The Ed25519 public keys of small order (agency#1014), for the vectors and the tests: a node reads none of them, and
//! checks no signature for one. They are the eight points of order 1, 2, 4 and 8 as the curve writes them, and the
//! three of them again with a `y` that is not reduced, which the curve's decoder takes as well.
use base64::engine::general_purpose::STANDARD;
use base64::Engine;

/// (what it is, its 32 bytes in hexadecimal).
pub const WEAK_ENCODINGS: [(&str, &str); 11] = [
    (
        "order 1, the identity",
        "0100000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "order 2",
        "ecffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
    ),
    (
        "order 4, x positive",
        "0000000000000000000000000000000000000000000000000000000000000000",
    ),
    (
        "order 4, x negative",
        "0000000000000000000000000000000000000000000000000000000000000080",
    ),
    (
        "order 8",
        "c7176a703d4dd84fba3c0b760d10670f2a2053fa2c39ccc64ec7fd7792ac037a",
    ),
    (
        "order 8, x negative",
        "c7176a703d4dd84fba3c0b760d10670f2a2053fa2c39ccc64ec7fd7792ac03fa",
    ),
    (
        "order 8, the other",
        "26e8958fc2b227b045c3f489f2ef98f0d5dfac05d3c63339b13802886d53fc05",
    ),
    (
        "order 8, the other, x negative",
        "26e8958fc2b227b045c3f489f2ef98f0d5dfac05d3c63339b13802886d53fc85",
    ),
    (
        "the identity with y not reduced",
        "eeffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
    ),
    (
        "order 4 with y not reduced",
        "edffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
    ),
    (
        "order 4 with y not reduced, x negative",
        "edffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
    ),
];

/// Points of the curve that are not of small order, written with a `y` that is not reduced (`p + k`): the decoder
/// takes them, and a node reads none, since a point has one text.
pub const NOT_CANONICAL: [(&str, &str); 2] = [
    (
        "y is p + 3",
        "f0ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
    ),
    (
        "y is p + 18",
        "ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
    ),
];

pub fn hex_to_bytes(hex: &str) -> Vec<u8> {
    (0..hex.len() / 2)
        .map(|at| u8::from_str_radix(&hex[2 * at..2 * at + 2], 16).unwrap())
        .collect()
}

/// A key's text, as a definition or a request writes it.
pub fn text_of(hex: &str) -> String {
    STANDARD.encode(hex_to_bytes(hex))
}

/// The vectors: each weak key's text, which no node reads, and the texts of other points that it does not read either.
pub fn weak_keys_vectors() -> serde_json::Value {
    let list = |all: &[(&str, &str)]| -> Vec<serde_json::Value> {
        all.iter()
            .map(|(what, hex)| serde_json::json!({ "what": what, "publicKey": text_of(hex) }))
            .collect()
    };
    serde_json::json!({ "keys": list(&WEAK_ENCODINGS), "notCanonical": list(&NOT_CANONICAL) })
}
