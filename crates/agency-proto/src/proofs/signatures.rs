use super::*;
use crate::{Kind, NotCompleted};

#[kani::proof]
#[kani::unwind(66)]
#[kani::stub(crate::canonical::canonical_of, canonical)]
#[kani::stub(PublicKey::verify, crypto)]
fn completion_requires_a_valid_signature() {
    let body: u8 = kani::any();
    let valid: bool = kani::any();
    let kind = if kani::any() {
        Kind::Envelope
    } else {
        Kind::Org
    };
    let signature = if valid { "r" } else { "u" }.to_owned();
    let result = Signed::completed(kind, body, id(), signature, &key(false));
    assert_eq!(result.is_ok(), valid);
    if let Err(error) = result {
        assert_eq!(error, NotCompleted::Signature);
    }
}
