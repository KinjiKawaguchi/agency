//! Message encryption for Web Push (RFC 8291) in the `aes128gcm` content coding of RFC 8188: the
//! application server's ECDH key and the browser's public key and authentication secret make the key
//! and the nonce of one AES-128-GCM record. The push service only ever sees the ciphertext, and its length: so that
//! the length says nothing of the notice, the node pads every message to `PADDED_MESSAGE` (zeros after the
//! delimiter, RFC 8188, section 2), which makes every body `BODY_LEN` octets.
use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes128Gcm, Nonce};
use hkdf::Hkdf;
use p256::ecdh::diffie_hellman;
use p256::{PublicKey, SecretKey};
use sha2::Sha256;

/// The record size written in the header: one record of at most this many octets.
const RECORD_SIZE: u32 = 4096;
/// The octets of a record besides the message: the padding delimiter and the GCM tag.
const RECORD_OVERHEAD: usize = 1 + 16;
/// The header: salt (16), record size (4), key id length (1), and the 65-octet public key as key id.
const HEADER_LEN: usize = 16 + 4 + 1 + 65;
/// The longest message one record holds (RFC 8291, section 4).
pub const MAX_MESSAGE: usize = RECORD_SIZE as usize - HEADER_LEN - RECORD_OVERHEAD;
/// The length of every body the node sends. The longest message of each kind of notice today (two texts of 200
/// characters of four octets each, and the facts) is under `PADDED_MESSAGE`, and it is half the most a push service
/// must take (RFC 8030, section 7.2).
pub const BODY_LEN: usize = 2048;
/// The length every message is padded to before it is encrypted.
pub const PADDED_MESSAGE: usize = BODY_LEN - HEADER_LEN - RECORD_OVERHEAD;

/// Why a message could not be encrypted. A subscription whose keys are refused will never take a message.
#[derive(Debug, PartialEq, Eq)]
pub enum EceError {
    /// The browser's public key is not a point of P-256, or its authentication secret is not 16 octets.
    BadSubscriptionKeys,
    TooLong,
}

/// The encrypted body of one push message: the header followed by the record, whose message is padded with zeros
/// to `padded_to` octets, so that the body's length is that of every message padded to the same length.
///
/// `as_secret` is an ECDH key made for this message alone and `salt` is 16 random octets; both are
/// arguments so that the RFC's own example can be checked.
pub fn encrypt(
    message: &[u8],
    padded_to: usize,
    ua_public: &[u8],
    auth_secret: &[u8],
    as_secret: &SecretKey,
    salt: [u8; 16],
) -> Result<Vec<u8>, EceError> {
    if message.len() > padded_to || padded_to > MAX_MESSAGE {
        return Err(EceError::TooLong);
    }
    if auth_secret.len() != 16 {
        return Err(EceError::BadSubscriptionKeys);
    }
    // The key info is made of the uncompressed points; a compressed key would give another, wrong, key.
    if ua_public.len() != 65 || ua_public.first() != Some(&0x04) {
        return Err(EceError::BadSubscriptionKeys);
    }
    let ua_key =
        PublicKey::from_sec1_bytes(ua_public).map_err(|_| EceError::BadSubscriptionKeys)?;
    let as_public = as_secret.public_key().to_sec1_bytes();
    let shared = diffie_hellman(as_secret.to_nonzero_scalar(), ua_key.as_affine());

    let mut key_info = b"WebPush: info\0".to_vec();
    key_info.extend_from_slice(ua_public);
    key_info.extend_from_slice(&as_public);
    let mut ikm = [0u8; 32];
    Hkdf::<Sha256>::new(Some(auth_secret), shared.raw_secret_bytes())
        .expand(&key_info, &mut ikm)
        .map_err(|_| EceError::BadSubscriptionKeys)?;

    let record_keys = Hkdf::<Sha256>::new(Some(&salt), &ikm);
    let mut cek = [0u8; 16];
    let mut nonce = [0u8; 12];
    record_keys
        .expand(b"Content-Encoding: aes128gcm\0", &mut cek)
        .and_then(|()| record_keys.expand(b"Content-Encoding: nonce\0", &mut nonce))
        .map_err(|_| EceError::BadSubscriptionKeys)?;

    // The last (here the only) record ends in the delimiter 0x02, and then the padding.
    let mut record = Vec::with_capacity(padded_to + 1);
    record.extend_from_slice(message);
    record.push(0x02);
    record.resize(padded_to + 1, 0);
    let sealed = Aes128Gcm::new((&cek).into())
        .encrypt(&Nonce::from(nonce), record.as_slice())
        .map_err(|_| EceError::BadSubscriptionKeys)?;

    let mut body = Vec::with_capacity(HEADER_LEN + sealed.len());
    body.extend_from_slice(&salt);
    body.extend_from_slice(&RECORD_SIZE.to_be_bytes());
    body.push(u8::try_from(as_public.len()).map_err(|_| EceError::TooLong)?);
    body.extend_from_slice(&as_public);
    body.extend_from_slice(&sealed);
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
    use base64::Engine;
    use p256::elliptic_curve::sec1::ToSec1Point;

    fn decode(text: &str) -> Vec<u8> {
        B64.decode(text.split_whitespace().collect::<String>())
            .unwrap()
    }

    /// RFC 8291, section 5 and appendix A: the same keys, secret, and salt in, the same bytes out.
    #[test]
    fn it_gives_the_bytes_of_the_rfcs_example() {
        let as_secret =
            SecretKey::from_slice(&decode("yfWPiYE-n46HLnH0KqZOF1fJJU3MYrct3AELtAQ-oRw")).unwrap();
        let ua_public = decode(
            "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4",
        );
        let salt: [u8; 16] = decode("DGv6ra1nlYgDCS1FRnbzlw").try_into().unwrap();
        let message = b"When I grow up, I want to be a watermelon";
        let body = encrypt(
            message,
            message.len(),
            &ua_public,
            &decode("BTBZMqHH6r4Tts7J_aSIgg"),
            &as_secret,
            salt,
        )
        .unwrap();
        // The RFC gives the header and the record as two base64url texts; joined as octets they are the body.
        let mut expected = decode(
            "DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8",
        );
        expected.extend(decode(
            "8pfeW0KbunFT06SuDKoJH9Ql87S1QUrdirN6GcG7sFz1y1sqLgVi1VhjVkHsUoEsbI_0LpXMuGvnzQ",
        ));
        assert_eq!(body, expected);
    }

    #[test]
    fn it_refuses_keys_that_cannot_be_a_subscription_and_a_message_that_does_not_fit() {
        let as_secret = SecretKey::from_slice(&[7u8; 32]).unwrap();
        let ua_public = as_secret.public_key().to_sec1_bytes();
        let good = |message: &[u8], key: &[u8], auth: &[u8]| {
            encrypt(message, MAX_MESSAGE, key, auth, &as_secret, [0; 16])
        };
        assert!(good(b"x", &ua_public, &[0; 16]).is_ok());
        assert_eq!(
            good(b"x", &ua_public, &[0; 15]),
            Err(EceError::BadSubscriptionKeys)
        );
        assert_eq!(
            good(b"x", &[4; 65], &[0; 16]),
            Err(EceError::BadSubscriptionKeys)
        );
        let compressed = as_secret.public_key().to_sec1_point(true);
        assert_eq!(
            good(b"x", compressed.as_bytes(), &[0; 16]),
            Err(EceError::BadSubscriptionKeys),
            "a compressed point is a key, but not the one RFC 8291 mixes in"
        );
        assert!(good(&vec![b'a'; MAX_MESSAGE], &ua_public, &[0; 16]).is_ok());
        assert_eq!(
            good(&vec![b'a'; MAX_MESSAGE + 1], &ua_public, &[0; 16]),
            Err(EceError::TooLong)
        );
        assert_eq!(MAX_MESSAGE, 3993, "the RFC's limit");
        assert_eq!(
            encrypt(b"xy", 1, &ua_public, &[0; 16], &as_secret, [0; 16]),
            Err(EceError::TooLong),
            "a message is never sent longer than it is padded to"
        );
    }

    /// RFC 8188, section 2: the record is the message, the delimiter 0x02, and zeros up to the padded length; every
    /// message padded to the same length gives a body of the same length.
    #[test]
    fn a_message_is_padded_with_zeros_after_the_delimiter() {
        let as_secret = SecretKey::from_slice(&[7u8; 32]).unwrap();
        let ua_secret = SecretKey::from_slice(&[9u8; 32]).unwrap();
        let ua_public = ua_secret.public_key().to_sec1_bytes();
        let auth = [1u8; 16];
        let short = encrypt(b"a", PADDED_MESSAGE, &ua_public, &auth, &as_secret, [0; 16]);
        let long = encrypt(
            &[b'b'; 900],
            PADDED_MESSAGE,
            &ua_public,
            &auth,
            &as_secret,
            [0; 16],
        );
        assert_eq!(short.as_ref().map(Vec::len), Ok(BODY_LEN));
        assert_eq!(long.as_ref().map(Vec::len), Ok(BODY_LEN));
        assert_eq!(BODY_LEN, HEADER_LEN + PADDED_MESSAGE + RECORD_OVERHEAD);

        // The receiving side's keys, as RFC 8291 section 3.4 makes them, to read the record back.
        let shared = diffie_hellman(
            ua_secret.to_nonzero_scalar(),
            as_secret.public_key().as_affine(),
        );
        let mut key_info = b"WebPush: info\0".to_vec();
        key_info.extend_from_slice(&ua_public);
        key_info.extend_from_slice(&as_secret.public_key().to_sec1_bytes());
        let mut ikm = [0u8; 32];
        Hkdf::<Sha256>::new(Some(&auth), shared.raw_secret_bytes())
            .expand(&key_info, &mut ikm)
            .unwrap();
        let keys = Hkdf::<Sha256>::new(Some(&[0u8; 16]), &ikm);
        let (mut cek, mut nonce) = ([0u8; 16], [0u8; 12]);
        keys.expand(b"Content-Encoding: aes128gcm\0", &mut cek)
            .unwrap();
        keys.expand(b"Content-Encoding: nonce\0", &mut nonce)
            .unwrap();
        let plain = Aes128Gcm::new((&cek).into())
            .decrypt(&Nonce::from(nonce), &short.unwrap()[HEADER_LEN..])
            .unwrap();
        let mut expected = b"a\x02".to_vec();
        expected.resize(PADDED_MESSAGE + 1, 0);
        assert_eq!(plain, expected);
    }
}
