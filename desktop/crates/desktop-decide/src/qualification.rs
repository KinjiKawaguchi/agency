//! The qualification run of a key provider on one machine (`docs/desktop-signing.md`, "Evidence for the implementation
//! review"): the steps a person runs on a physical machine, and the public record they leave.
//!
//! The run asks the provider for what the app relies on and writes down what it answered: the key's policy, a refusal
//! to export the private key, two successive signatures that each asked for the person's presence and verify, a
//! cancellation, a signature that may not ask, the same key after reopening, and the loss of the key. Nothing here
//! is platform code: the Windows adapter and the fake of the tests both answer `KeyUnderTest`.
//!
//! The record holds versions, the public key and a verdict for each check. It holds no private material, PIN or
//! authentication secret, because the run never receives one.
use crate::provider::{Outcome, Provider, SignRequest};
use crate::qualify::{KeyPolicy, qualify};
use agency_proto::PublicKey;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// The text every signature of the run is over: the same bytes each time, so that two signatures differ only in
/// what the provider did.
const TEXT: &[u8] = b"agency desktop key qualification";

/// The versions the record names: the operating system and the key provider, as the machine reports them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Versions {
    pub os: String,
    pub provider: String,
}

/// A key and its provider, with what the run needs besides signing. The adapter implements it for the platform; the
/// steps that need the person (a cancellation, the loss of the key) are theirs to perform when the adapter is asked.
pub trait KeyUnderTest: Provider {
    fn versions(&self) -> Versions;
    /// What the provider reports about the key it holds.
    fn policy(&self) -> KeyPolicy;
    fn public_key(&self) -> PublicKey;
    /// How many times the provider has asked the person for presence since the key was made.
    fn presence_asks(&self) -> u32;
    /// Tries to export the private key, and says whether the provider refused.
    fn refuses_private_export(&mut self) -> bool;
    /// Closes the key and opens it again as a new process would, and says whether it is the same public key.
    fn reopen(&mut self) -> bool;
    /// Arranges that the person cancels the next signature.
    fn cancel_next(&mut self);
    /// Removes the key from the provider.
    fn lose_key(&mut self);
}

/// One thing the run checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Check {
    PolicyAccepted,
    PrivateExportRefused,
    TwoSignaturesVerify,
    EachSignatureAskedPresence,
    CancellationMakesNoSignature,
    SilentAttemptMakesNoSignature,
    ReopenedKeySigns,
    KeyLossIsReported,
    StoreOpensNothingForAMissingName,
    StoreMakesAKeyThatQualifies,
    StoreReopensTheSameKey,
    StoreNeverReplacesAKey,
    StoreDeletesTheKey,
    MachineKeyIsKept,
}

impl Check {
    /// Every check of a whole run: a record qualifies a machine only with each of them.
    pub const ALL: [Self; 14] = [
        Self::PolicyAccepted,
        Self::PrivateExportRefused,
        Self::TwoSignaturesVerify,
        Self::EachSignatureAskedPresence,
        Self::CancellationMakesNoSignature,
        Self::SilentAttemptMakesNoSignature,
        Self::ReopenedKeySigns,
        Self::KeyLossIsReported,
        Self::StoreOpensNothingForAMissingName,
        Self::StoreMakesAKeyThatQualifies,
        Self::StoreReopensTheSameKey,
        Self::StoreNeverReplacesAKey,
        Self::StoreDeletesTheKey,
        Self::MachineKeyIsKept,
    ];
}

/// What a check found.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "result", content = "detail", rename_all = "kebab-case")]
pub enum Verdict {
    Passed,
    Failed(String),
    /// The run stopped before this check, because an earlier one it depends on failed.
    NotRun,
}

/// One check and what it found.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finding {
    pub check: Check,
    #[serde(flatten)]
    pub verdict: Verdict,
}

/// The public record of one run.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    pub versions: Versions,
    /// The public key, as the protocol writes it.
    pub public_key: String,
    /// The public key of the key the run left in this machine's store (`keep_machine_key`), when every check passed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub machine_key: Option<String>,
    pub checks: Vec<Finding>,
}

impl Finding {
    fn new(check: Check, verdict: Verdict) -> Self {
        Self { check, verdict }
    }
}

impl Record {
    /// Every check the record holds passed: a run that did all its checks may report the provider as qualified. A record
    /// read back from a file is judged by `has_passed_every_check`, which misses none.
    pub fn is_qualified(&self) -> bool {
        self.checks
            .iter()
            .all(|finding| finding.verdict == Verdict::Passed)
    }

    /// The record holds each check of a whole run once, and each passed.
    pub fn has_passed_every_check(&self) -> bool {
        self.checks.len() == Check::ALL.len()
            && Check::ALL.iter().all(|check| {
                self.checks
                    .iter()
                    .any(|finding| finding.check == *check && finding.verdict == Verdict::Passed)
            })
    }

    /// The record with the checks of another part of the run after its own: a record that holds a check that did not
    /// pass qualifies nothing.
    pub fn with_checks(&self, more: Vec<Finding>) -> Self {
        let mut checks = self.checks.clone();
        checks.extend(more);
        Self {
            checks,
            ..self.clone()
        }
    }

    /// The record as JSON with a final newline.
    pub fn to_json(&self) -> String {
        let mut text = serde_json::to_string_pretty(self).expect("a record is plain data");
        text.push('\n');
        text
    }
}

/// Runs every check against `key` and records the answers. A check that fails does not stop the others unless one
/// needs it: with no accepted policy nothing is signed, and with no first signature nothing is compared.
pub fn run(key: &mut impl KeyUnderTest) -> Record {
    let public_key = key.public_key();
    let mut checks = Vec::new();
    let policy_verdict = check_policy(key);
    let is_policy_accepted = policy_verdict == Verdict::Passed;
    checks.push(Finding::new(Check::PolicyAccepted, policy_verdict));
    checks.push(Finding::new(
        Check::PrivateExportRefused,
        export_verdict(key),
    ));
    if is_policy_accepted {
        checks.extend(signing_checks(key, &public_key));
    } else {
        checks.extend(skipped(&SIGNING_CHECKS));
    }
    Record {
        versions: key.versions(),
        public_key: public_key.encoded(),
        machine_key: None,
        checks,
    }
}

const SIGNING_CHECKS: [Check; 6] = [
    Check::TwoSignaturesVerify,
    Check::EachSignatureAskedPresence,
    Check::CancellationMakesNoSignature,
    Check::SilentAttemptMakesNoSignature,
    Check::ReopenedKeySigns,
    Check::KeyLossIsReported,
];

fn skipped(checks: &[Check]) -> Vec<Finding> {
    checks
        .iter()
        .map(|check| Finding::new(*check, Verdict::NotRun))
        .collect()
}

fn check_policy(key: &impl KeyUnderTest) -> Verdict {
    match qualify(&key.policy()) {
        Ok(_) => Verdict::Passed,
        Err(refusal) => Verdict::Failed(format!("the key policy is refused: {refusal:?}")),
    }
}

fn export_verdict(key: &mut impl KeyUnderTest) -> Verdict {
    if key.refuses_private_export() {
        Verdict::Passed
    } else {
        Verdict::Failed("the provider exported the private key".into())
    }
}

fn request(public_key: &PublicKey, is_silent: bool) -> SignRequest {
    SignRequest {
        key: public_key.clone(),
        digest: Sha256::digest(TEXT).into(),
        silent: is_silent,
    }
}

/// Whether `outcome` is a signature of the run's text that the protocol accepts for `public_key`.
fn is_valid_signature(public_key: &PublicKey, outcome: &Outcome) -> bool {
    let Outcome::Signed(raw) = outcome else {
        return false;
    };
    crate::complete::low_s(raw).is_some_and(|signature| public_key.verify(TEXT, &signature))
}

fn signing_checks(key: &mut impl KeyUnderTest, public_key: &PublicKey) -> Vec<Finding> {
    let asks_before = key.presence_asks();
    let first = key.sign(&request(public_key, false));
    let asks_after_first = key.presence_asks();
    let second = key.sign(&request(public_key, false));
    let asks_after_second = key.presence_asks();
    let are_both_valid =
        is_valid_signature(public_key, &first) && is_valid_signature(public_key, &second);
    let signatures = if are_both_valid {
        Verdict::Passed
    } else {
        Verdict::Failed("a signature did not verify, or none was given".into())
    };
    let is_each_asked =
        asks_after_first == asks_before + 1 && asks_after_second == asks_after_first + 1;
    let presence = if is_each_asked {
        Verdict::Passed
    } else {
        Verdict::Failed(format!(
            "presence asked {asks_before}, {asks_after_first}, {asks_after_second} times: not once for each signature"
        ))
    };
    vec![
        Finding::new(Check::TwoSignaturesVerify, signatures),
        Finding::new(Check::EachSignatureAskedPresence, presence),
        Finding::new(
            Check::CancellationMakesNoSignature,
            cancellation(key, public_key),
        ),
        Finding::new(
            Check::SilentAttemptMakesNoSignature,
            silent_attempt(key, public_key),
        ),
        Finding::new(Check::ReopenedKeySigns, reopened(key, public_key)),
        Finding::new(Check::KeyLossIsReported, key_loss(key, public_key)),
    ]
}

fn cancellation(key: &mut impl KeyUnderTest, public_key: &PublicKey) -> Verdict {
    key.cancel_next();
    match key.sign(&request(public_key, false)) {
        Outcome::Cancelled => Verdict::Passed,
        other => Verdict::Failed(format!("a cancelled signature answered {other:?}")),
    }
}

fn silent_attempt(key: &mut impl KeyUnderTest, public_key: &PublicKey) -> Verdict {
    match key.sign(&request(public_key, true)) {
        Outcome::SilentContext => Verdict::Passed,
        other => Verdict::Failed(format!("a silent attempt answered {other:?}")),
    }
}

fn reopened(key: &mut impl KeyUnderTest, public_key: &PublicKey) -> Verdict {
    if !key.reopen() {
        return Verdict::Failed("the reopened key is not the same public key".into());
    }
    let asks_before = key.presence_asks();
    let outcome = key.sign(&request(public_key, false));
    if !is_valid_signature(public_key, &outcome) {
        return Verdict::Failed("the reopened key gave no valid signature".into());
    }
    if key.presence_asks() != asks_before + 1 {
        return Verdict::Failed("the reopened key signed without asking for presence".into());
    }
    Verdict::Passed
}

fn key_loss(key: &mut impl KeyUnderTest, public_key: &PublicKey) -> Verdict {
    key.lose_key();
    match key.sign(&request(public_key, false)) {
        Outcome::KeyInvalidated => Verdict::Passed,
        other => Verdict::Failed(format!("a lost key answered {other:?}")),
    }
}

/// Writes the record to `path`: the file a qualification run on a machine leaves for the review.
pub fn write_record(path: &std::path::Path, record: &Record) -> std::io::Result<()> {
    std::fs::write(path, record.to_json())
}
