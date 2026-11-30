//! Signing in two phases (agency#1256): the text a platform key signs, then the document made only from a signature
//! that verifies over it. Held to the shared vectors, so a client that signs this way signs the same bytes as every
//! other implementation.
use agency_proto::{DeviceChange, Envelope, Id, Kind, Message, NotCompleted, PublicKey, Signed};
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;

fn vectors() -> Value {
    serde_json::from_str(include_str!("../../../testdata/vectors.json")).unwrap()
}

fn key(text: &Value) -> PublicKey {
    PublicKey::try_from(text.as_str().unwrap().to_owned()).unwrap()
}

fn text(value: &Value) -> String {
    value.as_str().unwrap().to_owned()
}

/// Both phases of one vector: its signing text is its kind line and canonical JSON, and its signature completes the
/// document, which then verifies; a changed signature, kind or key completes nothing.
fn holds<T: Serialize + DeserializeOwned + Clone + std::fmt::Debug>(
    kind: Kind,
    line: &str,
    canonical: &Value,
    signer: &str,
    signature: &Value,
    signed_by: &PublicKey,
    other: &PublicKey,
) {
    let body: T = serde_json::from_str(canonical.as_str().unwrap()).unwrap();
    let wanted = [line.as_bytes(), canonical.as_str().unwrap().as_bytes()].concat();
    assert_eq!(Signed::signing_text(kind, &body).unwrap(), wanted, "{line}");

    let signer = Id::parse(signer).unwrap();
    let done = Signed::completed(
        kind,
        body.clone(),
        signer.clone(),
        text(signature),
        signed_by,
    )
    .unwrap_or_else(|why| panic!("{line}: {why}"));
    assert!(done.verify(kind, signed_by));
    assert_eq!(done.signature, text(signature));

    let refused = |kind: Kind, signature: String, key: &PublicKey| {
        Signed::completed(kind, body.clone(), signer.clone(), signature, key).unwrap_err()
    };
    let other_kind = if kind == Kind::Message {
        Kind::Envelope
    } else {
        Kind::Message
    };
    assert_eq!(
        refused(other_kind, text(signature), signed_by),
        NotCompleted::Signature
    );
    assert_eq!(
        refused(kind, text(signature), other),
        NotCompleted::Signature
    );
    assert_eq!(
        refused(kind, "not base64".into(), signed_by),
        NotCompleted::Signature
    );
    let mut flipped = base64_bytes(&text(signature));
    flipped[0] ^= 1;
    assert_eq!(
        refused(kind, base64(&flipped), signed_by),
        NotCompleted::Signature
    );
}

fn base64_bytes(text: &str) -> Vec<u8> {
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD
        .decode(text)
        .unwrap()
}

fn base64(bytes: &[u8]) -> String {
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

#[test]
fn each_signed_vector_is_signed_and_completed_in_two_phases() {
    let v = vectors();
    let account = key(&v["publicKey"]);
    let device = key(&v["device"]["publicKey"]);
    let p256 = key(&v["p256Device"]["publicKey"]);
    for name in ["envelope", "commentEnvelope", "prioritizeEnvelope"] {
        let one = &v[name];
        holds::<Envelope>(
            Kind::Envelope,
            "agency/v1/envelope\n",
            &one["canonical"],
            one["signer"].as_str().unwrap(),
            &one["signature"],
            &device,
            &account,
        );
    }
    holds::<DeviceChange>(
        Kind::Device,
        "agency/v1/device\n",
        &v["deviceChange"]["canonical"],
        "alice",
        &v["deviceChange"]["signature"],
        &account,
        &device,
    );
    holds::<Message>(
        Kind::Message,
        "agency/v1/message\n",
        &v["message"]["canonical"],
        "laptop",
        &v["message"]["signature"],
        &device,
        &account,
    );
    let p256_message = &v["messageP256"];
    holds::<Message>(
        Kind::Message,
        "agency/v1/message\n",
        &p256_message["canonical"],
        p256_message["signer"].as_str().unwrap(),
        &p256_message["signature"],
        &key(&p256_message["publicKey"]),
        &device,
    );
    holds::<Envelope>(
        Kind::Envelope,
        "agency/v1/envelope\n",
        &v["commentEnvelope"]["canonical"],
        "laptop",
        &v["p256Device"]["commentSignature"],
        &p256,
        &device,
    );
}

#[test]
fn a_body_changed_between_the_phases_completes_nothing() {
    let v = vectors();
    let device = key(&v["device"]["publicKey"]);
    let mut body: Envelope =
        serde_json::from_str(v["envelope"]["canonical"].as_str().unwrap()).unwrap();
    body.payload.text.push('!');
    let refused = Signed::completed(
        Kind::Envelope,
        body,
        Id::parse("laptop").unwrap(),
        text(&v["envelope"]["signature"]),
        &device,
    )
    .unwrap_err();
    assert_eq!(refused, NotCompleted::Signature);
}
