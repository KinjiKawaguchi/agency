//! The recording fake provider and the fixtures the deciding tests share.
#![allow(dead_code)]
use agency_proto::view::AnswerWith;
use agency_proto::{EnvelopeId, EnvelopeKind, Id, PublicKey};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use desktop_decide::{Decidable, Draft, ExplanationKey, Outcome, Provider, SignRequest, Signer};
use p256::ecdsa::signature::hazmat::PrehashSigner;
use p256::ecdsa::{Signature, SigningKey};

pub const AT: &str = "2026-11-24T12:00:00Z";

pub fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

pub fn envelope_id(byte: u8) -> (EnvelopeId, String) {
    (EnvelopeId::from_bytes([byte; 16]), AT.to_owned())
}

pub fn signing_key(byte: u8) -> SigningKey {
    SigningKey::from_slice(&[byte; 32]).unwrap()
}

pub fn public(key: &SigningKey) -> PublicKey {
    let point = key.verifying_key().to_sec1_point(false);
    PublicKey::try_from(format!("p256:{}", STANDARD.encode(point.as_bytes()))).unwrap()
}

/// The app's device of the key `byte`, deciding for alice.
pub fn signer(byte: u8) -> Signer {
    let key = public(&signing_key(byte));
    Signer {
        account: id("alice"),
        device: key.device_id(),
        key,
    }
}

pub fn decidable(options: &[&str], explanation: &str) -> Decidable {
    Decidable {
        org: id("acme"),
        team: id("app"),
        answer_with: AnswerWith {
            kind: EnvelopeKind::Answer,
            target: "r-1".to_owned(),
        },
        option_keys: options.iter().map(|key| (*key).to_owned()).collect(),
        explanation: ExplanationKey::new(explanation),
    }
}

pub fn draft(choice: Option<&str>, text: &str) -> Draft {
    Draft {
        choice: choice.map(str::to_owned),
        text: text.to_owned(),
    }
}

/// How the fake answers each request.
#[derive(Clone, Debug)]
pub enum Answer {
    /// Signs the digest with its key and answers the low `s`.
    Low,
    /// Signs the digest with its key and answers the same signature with the high `s`, as platform ECDSA may.
    High,
    /// Answers this, signing nothing.
    Give(Outcome),
}

/// A key provider that records every request it gets and answers as told.
pub struct RecordingProvider {
    key: SigningKey,
    answer: Answer,
    pub requests: Vec<SignRequest>,
}

impl RecordingProvider {
    pub fn new(byte: u8, answer: Answer) -> Self {
        Self {
            key: signing_key(byte),
            answer,
            requests: Vec::new(),
        }
    }
}

impl Provider for RecordingProvider {
    fn sign(&mut self, request: &SignRequest) -> Outcome {
        self.requests.push(request.clone());
        match &self.answer {
            Answer::Give(outcome) => outcome.clone(),
            Answer::Low => Outcome::Signed(low(&self.key, &request.digest).to_vec()),
            Answer::High => Outcome::Signed(high(&low(&self.key, &request.digest)).to_vec()),
        }
    }
}

/// The signature of `key` over `digest`, with the low `s`.
pub fn low(key: &SigningKey, digest: &[u8; 32]) -> [u8; 64] {
    let signature: Signature = key.sign_prehash(digest).unwrap();
    signature.normalize_s().to_bytes().into()
}

/// The same signature as `low`, with `s` replaced by the group order minus `s`: valid, and refused by a node.
pub fn high(low: &[u8; 64]) -> [u8; 64] {
    let signature = Signature::from_slice(low).unwrap();
    let high = Signature::from_scalars(signature.r(), -*signature.s()).unwrap();
    assert_ne!(high, signature, "the high form differs");
    high.to_bytes().into()
}
