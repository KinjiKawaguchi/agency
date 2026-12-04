//! Binding of a message completion to its body, kind and selected device key.
use super::*;
use crate::Kind;

#[kani::proof]
#[kani::unwind(66)]
#[kani::stub(crate::canonical::canonical_of, super::message_body::canonical)]
#[kani::stub(PublicKey::verify, message_crypto)]
fn message_completion_binds_body_kind_and_key() {
    let body: u8 = u8::from(kani::any::<bool>());
    let signed_body: u8 = u8::from(kani::any::<bool>());
    let signing_key: bool = kani::any();
    let verifying_key: bool = kani::any();
    let message_kind: bool = kani::any();
    let signature = String::from_utf8(vec![
        if signing_key { b'u' } else { b'r' },
        if message_kind { b'm' } else { b'e' },
        b'0' + signed_body,
    ])
    .unwrap();
    let result = Signed::completed(Kind::Message, body, id(), signature, &key(verifying_key));
    assert_eq!(
        result.is_ok(),
        signing_key == verifying_key && message_kind && body == signed_body
    );
    if let Ok(signed) = result {
        assert_eq!(signed.body, body);
        assert_eq!(signed.signer, id());
        assert!(signed.unit.is_none() && signed.sequence.is_none());
    }
}

// A signature token identifies one opaque key, one kind and one body; no crypto arithmetic is claimed.
fn message_crypto(verifier: &PublicKey, text: &[u8], signature: &str) -> bool {
    let bytes = signature.as_bytes();
    if bytes.len() != 3 {
        return false;
    }
    let expected: &[u8] = match (bytes[1], bytes[2]) {
        (b'm', b'0') => b"agency/v1/message\n0",
        (b'm', b'1') => b"agency/v1/message\n1",
        (b'e', b'0') => b"agency/v1/envelope\n0",
        (b'e', b'1') => b"agency/v1/envelope\n1",
        _ => return false,
    };
    verifier == &key(bytes[0] == b'u') && text == expected
}
