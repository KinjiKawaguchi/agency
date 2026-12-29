//! The vectors of an owner device's approval of a draft (`root_approval`): the newest version, the draft and the node's words it
//! names, their digests, the approval's canonical text and signed text, and its signature by a browser's Ed25519 key and
//! by a phone's P-256 key. Kotlin, Swift and the web compute the same digests and texts from the same fields.
use super::device_vectors::p256_key;
use super::{genesis, successor};
use agency_proto::canonical::canonical_of;
use agency_proto::org::SignedOrg;
use agency_proto::root_approval::{
    approval_signing_text, check_root_approval, draft_code, draft_digest, words_digest, HeldDraft,
    RootApproval,
};
use agency_proto::{AccountKey, Custody, Device, Kind, OrgDefinition, Signed, Timestamp};
use base64::Engine;

const MADE: &str = "2026-12-16T12:00:00Z";
const ENDS: &str = "2026-12-16T12:10:00Z";

/// The org's owner, alice, with a browser (Ed25519, seed 9) and a phone (P-256, byte 0x0b).
fn newest(root: &AccountKey) -> (SignedOrg, Device, Device) {
    let browser_key = AccountKey::from_seed([9u8; 32]).public();
    let (_, phone_key) = p256_key(0x0b);
    let added = Timestamp::parse(MADE).unwrap();
    let browser = Device::new(
        browser_key.device_id(),
        "Browser".into(),
        browser_key,
        added.clone(),
    )
    .with_custody(Custody::Browser);
    let phone = Device::new(phone_key.device_id(), "Phone".into(), phone_key, added)
        .with_custody(Custody::Hardware);
    let devices = vec![browser.clone(), phone.clone()];
    let newest = successor(&genesis(root), root, |body| {
        body.people[0].devices = devices;
    });
    (newest, browser, phone)
}

fn approval(
    newest: &SignedOrg,
    draft: &OrgDefinition,
    words: &[String],
    device: &Device,
) -> RootApproval {
    RootApproval {
        org: newest.body.org.clone(),
        root: newest.body.root.public_key.clone(),
        account: newest.body.root.account.clone(),
        device: device.id.clone(),
        after: newest.body.version,
        after_digest: newest.digest(),
        draft: draft_digest(draft).unwrap(),
        words: words_digest(words),
        once: "00112233445566778899aabbccddeeff".into(),
        at: Timestamp::parse(MADE).unwrap(),
        ends: Timestamp::parse(ENDS).unwrap(),
    }
}

/// One approval: its canonical text, the exact bytes signed (as UTF-8), the signer and the signature, checked by the
/// production function against the newest before it is written.
fn entry(
    newest: &SignedOrg,
    held: HeldDraft<'_>,
    signed: &Signed<RootApproval>,
    key: &agency_proto::PublicKey,
) -> serde_json::Value {
    let now = agency_proto::clock::parse("2026-12-16T12:01:00Z").unwrap();
    let approver = check_root_approval(newest, held, signed, now).unwrap();
    assert_eq!(&approver.public_key, key);
    assert!(
        !signed.verify(Kind::Envelope, key),
        "an approval is no envelope"
    );
    serde_json::json!({
        "canonical": canonical_of(&signed.body).unwrap(),
        "signingText": String::from_utf8(approval_signing_text(&signed.body).unwrap()).unwrap(),
        "signer": signed.signer,
        "publicKey": key.encoded(),
        "signature": signed.signature,
    })
}

pub fn root_approval_vectors(root: &AccountKey) -> serde_json::Value {
    let (newest, browser, phone) = newest(root);
    let mut draft = OrgDefinition::successor_of(&newest, MADE.into());
    draft.label = "Acme Inc.".into();
    let words = vec!["rename the org from \"Acme\" to \"Acme Inc.\"".to_owned()];
    let (draft_text, words_text) = (draft_digest(&draft).unwrap(), words_digest(&words));
    let held = HeldDraft {
        draft: &draft_text,
        words: &words_text,
    };
    let browser_key = AccountKey::from_seed([9u8; 32]);
    let by_browser = approval(&newest, &draft, &words, &browser);
    let by_browser = Signed::sign(
        Kind::RootApproval,
        by_browser,
        browser.id.clone(),
        &browser_key,
    )
    .unwrap();
    let by_phone = approval(&newest, &draft, &words, &phone);
    let (phone_key, _) = p256_key(0x0b);
    let text = approval_signing_text(&by_phone).unwrap();
    let signature: p256::ecdsa::Signature =
        p256::ecdsa::signature::Signer::<p256::ecdsa::Signature>::sign(&phone_key, &text)
            .normalize_s();
    let signature = base64::engine::general_purpose::STANDARD.encode(signature.to_bytes());
    let by_phone = Signed::completed(
        Kind::RootApproval,
        by_phone,
        phone.id.clone(),
        signature,
        &phone.public_key,
    )
    .unwrap();
    serde_json::json!({
        "newest": { "canonical": canonical_of(&newest.body).unwrap(), "digest": newest.digest(), "signature": newest.signature },
        "draft": { "canonical": canonical_of(&draft).unwrap(), "digest": draft_text },
        "words": { "lines": words, "canonical": canonical_of(&words).unwrap(), "digest": words_text },
        "browser": entry(&newest, held, &by_browser, &browser.public_key),
        "phone": entry(&newest, held, &by_phone, &phone.public_key),
    })
}

/// The code of the draft of `rootApproval`, which the root key's prompt says and the app shows.
pub fn draft_code_vector(root: &AccountKey) -> serde_json::Value {
    let (newest, _, _) = newest(root);
    let mut draft = OrgDefinition::successor_of(&newest, MADE.into());
    draft.label = "Acme Inc.".into();
    let digest = draft_digest(&draft).unwrap();
    serde_json::json!({ "draft": digest, "code": draft_code(&digest) })
}
