//! The key a redeem of a claim link names is taken only from its holder (`claim::proves_key`).
use super::*;
use crate::claim::proves_key;

#[kani::proof]
#[kani::unwind(66)]
#[kani::stub(PublicKey::verify, redeem_crypto)]
fn a_redeem_proves_its_key_only_with_that_keys_signature_over_its_code() {
    let signing_key: bool = kani::any();
    let named_key: bool = kani::any();
    let signed_code: bool = kani::any();
    let sent_code: bool = kani::any();
    let redeem_kind: bool = kani::any();
    let signature = String::from_utf8(vec![
        if signing_key { b'u' } else { b'r' },
        if redeem_kind { b'c' } else { b'm' },
        if signed_code { b'b' } else { b'a' },
    ])
    .unwrap();
    let proved = if sent_code {
        proves_key(&key(named_key), "b", &signature)
    } else {
        proves_key(&key(named_key), "a", &signature)
    };
    assert_eq!(
        proved,
        signing_key == named_key && redeem_kind && signed_code == sent_code
    );
    kani::cover!(proved);
    kani::cover!(!proved);
}

// A signature token identifies one opaque key, one kind and one code; no crypto arithmetic is claimed.
fn redeem_crypto(verifier: &PublicKey, text: &[u8], signature: &str) -> bool {
    let bytes = signature.as_bytes();
    if bytes.len() != 3 {
        return false;
    }
    let expected: &[u8] = match (bytes[1], bytes[2]) {
        (b'c', b'a') => b"agency/v1/claim-redeem\na",
        (b'c', b'b') => b"agency/v1/claim-redeem\nb",
        (b'm', b'a') => b"agency/v1/message\na",
        (b'm', b'b') => b"agency/v1/message\nb",
        _ => return false,
    };
    verifier == &key(bytes[0] == b'u') && text == expected
}
