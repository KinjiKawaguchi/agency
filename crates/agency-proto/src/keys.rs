//! Keys. Account and root keys are Ed25519: a private key never leaves its owner's node; public keys and
//! fingerprints go in org definitions and invite links. A device key is Ed25519 or P-256 (ECDSA with
//! SHA-256), so a phone can keep it in hardware that only does P-256.
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fmt;
use ts_rs::TS;

/// How a P-256 key is written: this prefix, then its uncompressed SEC1 point.
const P256_PREFIX: &str = "p256:";
/// An uncompressed SEC1 point: 0x04, then x and y (32 bytes each).
const P256_LENGTH: usize = 65;

#[derive(Clone, PartialEq, Eq, Hash)]
enum Key {
    Ed25519(VerifyingKey),
    /// Checked to be a point on the curve when read.
    P256([u8; P256_LENGTH]),
}

/// A public key. Ed25519: its 32 bytes in standard base64 with padding. P-256: `p256:` and its 65-byte
/// uncompressed point (0x04, x, y) in standard base64 with padding; no other form is read, so one key
/// has one text, one fingerprint, and one device id.
#[derive(Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(try_from = "String", into = "String")]
#[ts(export, type = "string")]
pub struct PublicKey(Key);

impl PublicKey {
    /// The key's own bytes: 32 for Ed25519, the 65-byte point for P-256.
    pub(crate) fn bytes(&self) -> &[u8] {
        match &self.0 {
            Key::Ed25519(key) => key.as_bytes(),
            Key::P256(point) => point,
        }
    }

    /// Account and root keys must be Ed25519; only a device key may be P-256.
    pub fn is_ed25519(&self) -> bool {
        matches!(self.0, Key::Ed25519(_))
    }

    /// Fingerprint: the first 16 bytes of the SHA-256 of the key's bytes, as hex (32 characters).
    pub fn fingerprint(&self) -> String {
        Sha256::digest(self.bytes())[..16]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    /// The code a person compares on two devices before one adds the other: the fingerprint's first
    /// 12 hex characters in groups of 4 (`3f2a-9c01-77be`). 48 bits, so a node relaying the key cannot
    /// find another key with the same code while the person is pairing.
    pub fn pairing_code(&self) -> String {
        let fingerprint = self.fingerprint();
        [&fingerprint[0..4], &fingerprint[4..8], &fingerprint[8..12]].join("-")
    }

    /// The id a client gives the device that holds this key: `d-` and the pairing code without dashes.
    pub fn device_id(&self) -> crate::ids::Id {
        crate::ids::Id::parse(&format!("d-{}", &self.fingerprint()[..12]))
            .expect("d- and 12 hex characters is an id")
    }

    /// Checks a signature in standard base64: Ed25519 (64 bytes, checked strictly: a signature whose `R` or whose
    /// key is of small order, or whose `s` is not reduced, is refused), or for P-256 ECDSA with SHA-256 over the
    /// message as 64 bytes `r` then `s`, with the low `s` only (at most half the group order), so that a document has
    /// one valid signature for each key whichever kind it is.
    pub fn verify(&self, message: &[u8], signature: &str) -> bool {
        let Ok(bytes) = STANDARD.decode(signature) else {
            return false;
        };
        match &self.0 {
            Key::Ed25519(key) => Signature::from_slice(&bytes)
                .is_ok_and(|signature| key.verify_strict(message, &signature).is_ok()),
            Key::P256(point) => verify_p256(point, message, &bytes),
        }
    }

    pub fn encoded(&self) -> String {
        match &self.0 {
            Key::Ed25519(key) => STANDARD.encode(key.as_bytes()),
            Key::P256(point) => format!("{P256_PREFIX}{}", STANDARD.encode(point)),
        }
    }
}

fn verify_p256(point: &[u8], message: &[u8], signature: &[u8]) -> bool {
    use p256::ecdsa::signature::Verifier as _;
    let Ok(key) = p256::ecdsa::VerifyingKey::from_sec1_bytes(point) else {
        return false;
    };
    p256::ecdsa::Signature::from_slice(signature).is_ok_and(|signature| {
        let is_low_s = signature.normalize_s() == signature;
        is_low_s && key.verify(message, &signature).is_ok()
    })
}

fn read_p256(encoded: &str) -> Result<PublicKey, String> {
    let bytes = STANDARD
        .decode(encoded.as_bytes())
        .map_err(|_| "the public key is not base64".to_owned())?;
    let point: [u8; P256_LENGTH] = bytes
        .try_into()
        .map_err(|_| "a P-256 key is its 65-byte uncompressed point".to_owned())?;
    if point[0] != 0x04 || p256::ecdsa::VerifyingKey::from_sec1_bytes(&point).is_err() {
        return Err("not a valid P-256 key".into());
    }
    Ok(PublicKey(Key::P256(point)))
}

impl TryFrom<String> for PublicKey {
    type Error = String;
    fn try_from(raw: String) -> Result<Self, Self::Error> {
        if let Some(encoded) = raw.strip_prefix(P256_PREFIX) {
            return read_p256(encoded);
        }
        let bytes = STANDARD
            .decode(raw.as_bytes())
            .map_err(|_| "the public key is not base64".to_owned())?;
        let array: [u8; 32] = bytes
            .try_into()
            .map_err(|_| "a public key is 32 bytes".to_owned())?;
        let key =
            VerifyingKey::from_bytes(&array).map_err(|_| "not a valid public key".to_owned())?;
        if key.is_weak() {
            return Err(WEAK_KEY.to_owned());
        }
        // The curve's decoder takes a `y` that is not reduced (`p + 3`) as the point of `y`, which would give a point
        // a second text and a second fingerprint: only the text the point is written as is read.
        if key.to_edwards().compress().to_bytes() != array {
            return Err("a public key is written as its canonical 32 bytes".to_owned());
        }
        Ok(Self(Key::Ed25519(key)))
    }
}

/// Why a key of small order is refused: no node reads one.
const WEAK_KEY: &str = "a weak public key (a point of small order) is refused";

/// Whether `raw` is the text of an Ed25519 public key that no node reads: a point of small order, or a point written
/// otherwise than as its canonical bytes. A text that is no key at all is not one: this finds the keys a node of an
/// older release took, in what it kept.
pub fn is_refused_encoding(raw: &str) -> bool {
    STANDARD
        .decode(raw.as_bytes())
        .ok()
        .and_then(|bytes| <[u8; 32]>::try_from(bytes).ok())
        .is_some_and(|array| {
            VerifyingKey::from_bytes(&array)
                .is_ok_and(|key| key.is_weak() || key.to_edwards().compress().to_bytes() != array)
        })
}

impl From<PublicKey> for String {
    fn from(key: PublicKey) -> Self {
        key.encoded()
    }
}

impl fmt::Debug for PublicKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PublicKey({})", self.fingerprint())
    }
}

/// An account's private key. It is stored as its 32-byte seed in base64 (the caller makes the file mode 0600).
pub struct AccountKey(SigningKey);

impl AccountKey {
    pub fn generate() -> Self {
        let mut seed = [0u8; 32];
        getrandom::fill(&mut seed).expect("the operating system gives random bytes");
        Self::from_seed(seed)
    }

    /// From a fixed seed (for test vectors).
    pub fn from_seed(seed: [u8; 32]) -> Self {
        Self(SigningKey::from_bytes(&seed))
    }

    pub fn from_encoded(raw: &str) -> Option<Self> {
        let bytes = STANDARD.decode(raw.trim()).ok()?;
        let seed: [u8; 32] = bytes.try_into().ok()?;
        Some(Self::from_seed(seed))
    }

    pub fn encoded(&self) -> String {
        STANDARD.encode(self.0.to_bytes())
    }

    /// The 32-byte seed, for a key that is written down rather than stored (a recovery key's words).
    pub fn seed(&self) -> [u8; 32] {
        self.0.to_bytes()
    }

    pub fn public(&self) -> PublicKey {
        PublicKey(Key::Ed25519(self.0.verifying_key()))
    }

    pub fn sign(&self, message: &[u8]) -> String {
        STANDARD.encode(self.0.sign(message).to_bytes())
    }
}

impl fmt::Debug for AccountKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "AccountKey({})", self.public().fingerprint())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The identity point, which has order 1.
    fn identity() -> VerifyingKey {
        let mut bytes = [0u8; 32];
        bytes[0] = 1;
        VerifyingKey::from_bytes(&bytes).unwrap()
    }

    #[test]
    fn a_signature_for_a_key_of_small_order_is_never_taken() {
        use ed25519_dalek::Verifier;
        let forged = {
            let mut bytes = [0u8; 64];
            bytes[0] = 1;
            Signature::from_bytes(&bytes)
        };
        // The check that is not strict takes this signature; the strict one is the one `verify` makes.
        assert!(identity().verify(b"any message", &forged).is_ok());
        let weak = PublicKey(Key::Ed25519(identity()));
        assert!(!weak.verify(b"any message", &STANDARD.encode(forged.to_bytes())));
        assert!(
            PublicKey::try_from(weak.encoded()).is_err(),
            "and the key is not read"
        );
    }

    #[test]
    fn a_p256_signature_is_taken_with_its_low_s_and_never_with_its_high_s() {
        use p256::ecdsa::signature::Signer;
        let key = p256::ecdsa::SigningKey::from_slice(&[0x0b; 32]).unwrap();
        let point = key.verifying_key().to_sec1_point(false);
        let public =
            PublicKey::try_from(format!("p256:{}", STANDARD.encode(point.as_bytes()))).unwrap();
        let signature: p256::ecdsa::Signature = key.sign(b"hello");
        let low = signature.normalize_s();
        let high = p256::ecdsa::Signature::from_scalars(low.r(), -*low.s()).unwrap();
        assert_ne!(high, low, "the high form of the same signature");
        assert!(public.verify(b"hello", &STANDARD.encode(low.to_bytes())));
        assert!(
            !public.verify(b"hello", &STANDARD.encode(high.to_bytes())),
            "a valid signature with the high s is refused"
        );
        assert!(!public.verify(b"hellO", &STANDARD.encode(low.to_bytes())));
    }

    #[test]
    fn round_trips_and_rejects_other_keys() {
        let key = AccountKey::generate();
        let restored = AccountKey::from_encoded(&key.encoded()).expect("readable");
        let signature = restored.sign(b"hello");
        assert!(key.public().verify(b"hello", &signature));
        assert!(!key.public().verify(b"hellO", &signature));
        assert!(!AccountKey::generate().public().verify(b"hello", &signature));
        assert!(!key.public().verify(b"hello", "not base64"));
    }

    #[test]
    fn public_key_text_is_validated() {
        let key = AccountKey::generate().public();
        assert_eq!(PublicKey::try_from(key.encoded()).expect("readable"), key);
        assert!(PublicKey::try_from("AAAA".to_owned()).is_err());
        assert_eq!(key.fingerprint().len(), 32);
    }
}

#[cfg(any(kani, test))]
#[path = "proofs/mod.rs"]
mod proofs;
