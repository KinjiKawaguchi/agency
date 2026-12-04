//! P6 of #2138: a document exists only for a signature that verifies against the kept public key and the prepared
//! bytes, and its signature is the provider's with `s` made the low one, the only form a node accepts.
mod support;

use agency_proto::{Envelope, Signed};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use desktop_decide::{ExplanationKey, NoDocument, Outcome, SendKind, complete, low_s, prepare};
use proptest::prelude::*;
use sha2::{Digest, Sha256};
use support::{decidable, draft, envelope_id, high, low, signer, signing_key};

fn prepared(text: &str) -> desktop_decide::Prepared {
    prepare(
        &decidable(&["ship"], "first"),
        &draft(Some("ship"), text),
        SendKind::Decide,
        &signer(9),
        &ExplanationKey::new("first"),
        envelope_id(1),
    )
    .unwrap()
}

fn digest(prepared: &desktop_decide::Prepared) -> [u8; 32] {
    Sha256::digest(prepared.signing_text()).into()
}

fn document(text: &str, raw: Vec<u8>) -> Result<Signed<Envelope>, NoDocument> {
    complete(prepared(text), Outcome::Signed(raw), &signer(9))
}

proptest! {
    #[test]
    fn a_high_s_signature_still_gives_a_document_with_the_low_s(text in "[a-z ]{1,60}") {
        let low = low(&signing_key(9), &digest(&prepared(&text)));
        let high = high(&low);
        let from_high = document(&text, high.to_vec());
        prop_assert_eq!(from_high.as_ref().map(|document| document.signature.clone()), Ok(STANDARD.encode(low)));
        prop_assert_eq!(from_high, document(&text, low.to_vec()), "the same document from either form");
    }

    #[test]
    fn only_a_signature_by_the_kept_key_over_the_prepared_bytes_gives_a_document(
        text in "[a-z ]{1,60}",
        other in 10u8..=200,
        noise in prop::array::uniform32(any::<u8>()),
    ) {
        let prepared_digest = digest(&prepared(&text));
        let by_another = low(&signing_key(other), &prepared_digest);
        prop_assert_eq!(document(&text, by_another.to_vec()), Err(NoDocument::DoesNotVerify));

        let over_other_bytes = low(&signing_key(9), &Sha256::digest(format!("{text}!")).into());
        prop_assert_eq!(document(&text, over_other_bytes.to_vec()), Err(NoDocument::DoesNotVerify));

        let made_up = [noise, noise].concat();
        prop_assert!(document(&text, made_up).is_err());

        let valid = low(&signing_key(9), &prepared_digest);
        prop_assert_eq!(document(&text, valid[..63].to_vec()), Err(NoDocument::Malformed));
        prop_assert!(document(&text, valid.to_vec()).is_ok());
    }
}

#[test]
fn low_s_leaves_a_low_signature_as_it_is_and_reads_only_64_bytes() {
    let low = low(&signing_key(9), &[3; 32]);
    assert_eq!(low_s(&low), Some(STANDARD.encode(low)));
    assert_eq!(low_s(&high(&low)), Some(STANDARD.encode(low)));
    assert_eq!(low_s(&low[..63]), None);
    assert_eq!(low_s(&[low.as_slice(), &[0]].concat()), None);
    assert_eq!(low_s(&[0; 64]), None, "zero scalars are no signature");
}
