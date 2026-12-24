//! The recording fake provider and the fixtures the deciding tests share.
#![allow(dead_code)]
use agency_proto::view::AnswerWith;
use agency_proto::{EnvelopeId, EnvelopeKind, Id, PublicKey};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use desktop_decide::{
    Check, Decidable, Draft, ExplanationKey, Finding, HeldKey, KeyStore, Outcome, Provider,
    ProviderFacts, ProviderKind, QualificationRecords, RawKey, Record, SignRequest, Signer,
    StoreFailure, Verdict, Versions,
};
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

impl RawKey for RecordingProvider {
    fn sign_raw(&mut self, request: &SignRequest) -> Outcome {
        self.sign(request)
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

/// What a hardware key that is accepted reports.
pub const GOOD_FACTS: ProviderFacts = ProviderFacts {
    provider: ProviderKind::Hardware,
    is_exportable: false,
    is_archivable: false,
    asks_presence_each_use: true,
};

/// One store operation, in the order the fake got them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Call {
    Open(String),
    Create(String),
    Delete(String),
}

/// A platform key store in memory: keys by reference, each a test key (`byte`) with the facts it reports. It records
/// every call, makes a key with `made_facts` and never overwrites one.
pub struct FakeStore {
    pub keys: std::collections::BTreeMap<String, (u8, ProviderFacts)>,
    pub calls: Vec<Call>,
    pub made_facts: ProviderFacts,
    pub failure: Option<StoreFailure>,
    next_byte: u8,
}

impl FakeStore {
    pub fn new() -> Self {
        Self {
            keys: std::collections::BTreeMap::new(),
            calls: Vec::new(),
            made_facts: GOOD_FACTS,
            failure: None,
            next_byte: 100,
        }
    }

    pub fn with_key(mut self, reference: &str, byte: u8, facts: ProviderFacts) -> Self {
        self.keys.insert(reference.to_owned(), (byte, facts));
        self
    }

    fn held(byte: u8, facts: ProviderFacts) -> HeldKey<RecordingProvider> {
        HeldKey {
            key: RecordingProvider::new(byte, Answer::Low),
            public: public(&signing_key(byte)),
            facts,
        }
    }
}

impl KeyStore for FakeStore {
    type Key = RecordingProvider;

    fn open(&mut self, reference: &str) -> Result<HeldKey<RecordingProvider>, StoreFailure> {
        self.calls.push(Call::Open(reference.to_owned()));
        if let Some(failure) = self.failure {
            return Err(failure);
        }
        let (byte, facts) = *self.keys.get(reference).ok_or(StoreFailure::Missing)?;
        Ok(Self::held(byte, facts))
    }

    fn create(&mut self, reference: &str) -> Result<HeldKey<RecordingProvider>, StoreFailure> {
        self.calls.push(Call::Create(reference.to_owned()));
        if let Some(failure) = self.failure {
            return Err(failure);
        }
        if self.keys.contains_key(reference) {
            return Err(StoreFailure::Exists);
        }
        let byte = self.next_byte;
        self.next_byte += 1;
        self.keys
            .insert(reference.to_owned(), (byte, self.made_facts));
        Ok(Self::held(byte, self.made_facts))
    }

    fn delete(&mut self, reference: &str) {
        self.calls.push(Call::Delete(reference.to_owned()));
        self.keys.remove(reference);
    }
}

/// The test key that a qualified machine keeps.
pub const MACHINE_KEY: u8 = 200;

/// The record of a run whose every check passed and that left `MACHINE_KEY` on the machine.
pub fn passed_record() -> Record {
    Record {
        versions: Versions {
            os: "ExampleOS 1.0".into(),
            provider: "Example provider 2.0".into(),
        },
        public_key: public(&signing_key(5)).encoded(),
        machine_key: Some(public(&signing_key(MACHINE_KEY)).encoded()),
        checks: Check::ALL
            .map(|check| Finding {
                check,
                verdict: Verdict::Passed,
            })
            .to_vec(),
    }
}

/// The machine's record in memory, and how often it was read.
pub struct Records {
    pub record: Option<Record>,
    pub reads: usize,
}

impl Records {
    pub fn of(record: Option<Record>) -> Self {
        Self { record, reads: 0 }
    }
}

impl QualificationRecords for Records {
    fn load(&mut self) -> Option<Record> {
        self.reads += 1;
        self.record.clone()
    }
}
