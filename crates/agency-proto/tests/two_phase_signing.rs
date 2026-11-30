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
    assert_eq!(
        done.signer, signer,
        "the document names the signer it was given"
    );
    assert!(done.unit.is_none() && done.sequence.is_none());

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

/// A spelling of the signature that is not the one the protocol writes (standard base64 with its padding) completes
/// nothing, so that one signature is one document and a digest of it is one value.
#[test]
fn a_signature_in_another_spelling_completes_nothing() {
    let v = vectors();
    let device = key(&v["device"]["publicKey"]);
    let body: Envelope =
        serde_json::from_str(v["envelope"]["canonical"].as_str().unwrap()).unwrap();
    let signature = text(&v["envelope"]["signature"]);
    assert!(
        signature.ends_with('='),
        "the vector's signature has padding"
    );
    let spellings = [
        signature.trim_end_matches('=').to_owned(),
        signature.replace('+', "-").replace('/', "_"),
        format!(" {signature}"),
    ];
    for spelled in spellings {
        let refused = Signed::completed(
            Kind::Envelope,
            body.clone(),
            Id::parse("laptop").unwrap(),
            spelled.clone(),
            &device,
        );
        assert_eq!(refused.unwrap_err(), NotCompleted::Signature, "{spelled:?}");
    }
}

/// A platform key (the Secure Enclave, Android Keystore) answers an ECDSA signature in DER; the protocol reads a
/// P-256 signature as the 64 bytes `r` then `s`. The native side converts, and a DER signature completes nothing.
#[test]
fn a_der_p256_signature_completes_nothing_and_the_raw_one_does() {
    let v = vectors();
    let p256 = key(&v["p256Device"]["publicKey"]);
    let body: Envelope =
        serde_json::from_str(v["commentEnvelope"]["canonical"].as_str().unwrap()).unwrap();
    let raw = base64_bytes(&text(&v["p256Device"]["commentSignature"]));
    let der = p256::ecdsa::Signature::from_slice(&raw).unwrap().to_der();
    let complete = |signature: String| {
        Signed::completed(
            Kind::Envelope,
            body.clone(),
            Id::parse("laptop").unwrap(),
            signature,
            &p256,
        )
    };
    assert!(complete(base64(&raw)).is_ok());
    assert_eq!(
        complete(base64(der.as_bytes())).unwrap_err(),
        NotCompleted::Signature
    );
}

/// A body that cannot be written as canonical JSON is no body: `Body`, not a signature that failed.
#[test]
fn a_body_that_cannot_be_written_completes_nothing_and_says_so() {
    #[derive(Debug, serde::Deserialize)]
    struct Unwritable;
    impl Serialize for Unwritable {
        fn serialize<S: serde::Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
            Err(serde::ser::Error::custom("cannot be written"))
        }
    }
    let v = vectors();
    let device = key(&v["device"]["publicKey"]);
    let refused = Signed::completed(
        Kind::Envelope,
        Unwritable,
        Id::parse("laptop").unwrap(),
        text(&v["envelope"]["signature"]),
        &device,
    );
    assert_eq!(refused.unwrap_err(), NotCompleted::Body);
    assert!(Signed::<Unwritable>::signing_text(Kind::Envelope, &Unwritable).is_err());
}
