//! P2 and P7 of #2138 as a run: the qualification run leaves a public record, passes only a provider that holds up
//! under every step, and names the step that a provider fails.
mod support;

use agency_proto::PublicKey;
use desktop_decide::{
    Check, KeyPolicy, KeyUnderTest, Outcome, Provider, ProviderKind, Record, SignRequest, Verdict,
    Versions, run_qualification, write_record,
};
use support::{high, low, public, signing_key};

const KEY: u8 = 5;

/// A provider that behaves as the app needs, and one fault at a time.
#[derive(Clone, Default)]
struct Fake {
    is_software: bool,
    exports: bool,
    signs_silently: bool,
    forgets_presence_after_first: bool,
    ignores_cancel: bool,
    reopens_as_another_key: bool,
    keeps_key_after_loss: bool,
    gives_high_s: bool,
    signs_another_text: bool,
    asks: u32,
    is_cancel_armed: bool,
    is_lost: bool,
    signatures: u32,
}

impl Fake {
    fn with(fault: impl FnOnce(&mut Self)) -> Self {
        let mut fake = Self::default();
        fault(&mut fake);
        fake
    }
}

impl Provider for Fake {
    fn sign(&mut self, request: &SignRequest) -> Outcome {
        if self.is_lost && !self.keeps_key_after_loss {
            return Outcome::KeyInvalidated;
        }
        if request.silent && !self.signs_silently {
            return Outcome::SilentContext;
        }
        if self.is_cancel_armed && !self.ignores_cancel {
            self.is_cancel_armed = false;
            self.asks += 1;
            return Outcome::Cancelled;
        }
        self.signatures += 1;
        let is_unasked = self.forgets_presence_after_first && self.signatures > 1;
        if !is_unasked && !request.silent {
            self.asks += 1;
        }
        let digest = if self.signs_another_text {
            [0; 32]
        } else {
            request.digest
        };
        let signature = low(&signing_key(KEY), &digest);
        if self.gives_high_s {
            Outcome::Signed(high(&signature).to_vec())
        } else {
            Outcome::Signed(signature.to_vec())
        }
    }
}

impl KeyUnderTest for Fake {
    fn versions(&self) -> Versions {
        Versions {
            os: "ExampleOS 1.0".into(),
            provider: "Example provider 2.0".into(),
        }
    }

    fn policy(&self) -> KeyPolicy {
        KeyPolicy {
            provider: if self.is_software {
                ProviderKind::Software
            } else {
                ProviderKind::Hardware
            },
            is_generated_in_provider: true,
            is_exportable: false,
            is_archivable: false,
            asks_presence_each_use: true,
        }
    }

    fn public_key(&self) -> PublicKey {
        public(&signing_key(KEY))
    }

    fn presence_asks(&self) -> u32 {
        self.asks
    }

    fn refuses_private_export(&mut self) -> bool {
        !self.exports
    }

    fn reopen(&mut self) -> bool {
        !self.reopens_as_another_key
    }

    fn cancel_next(&mut self) {
        self.is_cancel_armed = true;
    }

    fn lose_key(&mut self) {
        self.is_lost = true;
    }
}

fn is_every_check_passed(record: &Record) -> bool {
    record
        .checks
        .iter()
        .all(|finding| finding.verdict == Verdict::Passed)
}

fn failed_checks(fake: &mut Fake) -> Vec<Check> {
    run_qualification(fake)
        .checks
        .into_iter()
        .filter(|finding| matches!(finding.verdict, Verdict::Failed(_)))
        .map(|finding| finding.check)
        .collect()
}

#[test]
fn a_provider_that_holds_up_under_every_step_passes_every_check_of_the_run() {
    let record = run_qualification(&mut Fake::default());
    assert!(is_every_check_passed(&record), "{record:?}");
    let checks: Vec<Check> = record.checks.iter().map(|finding| finding.check).collect();
    assert_eq!(checks, Check::ALL[..8]);
    assert!(
        !record.is_qualified(),
        "the key store's checks are not in it yet"
    );
}

#[test]
fn a_high_s_signature_is_still_a_valid_signature() {
    let record = run_qualification(&mut Fake::with(|fake| fake.gives_high_s = true));
    assert!(is_every_check_passed(&record), "{record:?}");
}

#[test]
fn a_software_provider_is_refused_and_nothing_is_signed() {
    let mut fake = Fake::with(|fake| fake.is_software = true);
    let record = run_qualification(&mut fake);
    assert!(!is_every_check_passed(&record));
    assert_eq!(failed_checks(&mut fake), vec![Check::PolicyAccepted]);
    assert_eq!(fake.signatures, 0, "no signature is asked of a refused key");
    let not_run = record
        .checks
        .iter()
        .filter(|finding| finding.verdict == Verdict::NotRun)
        .count();
    assert_eq!(not_run, 6);
}

#[test]
fn a_provider_that_exports_the_private_key_fails_that_check_only() {
    let mut fake = Fake::with(|fake| fake.exports = true);
    assert_eq!(failed_checks(&mut fake), vec![Check::PrivateExportRefused]);
}

#[test]
fn a_signature_that_does_not_verify_fails_the_signature_checks() {
    let mut fake = Fake::with(|fake| fake.signs_another_text = true);
    assert_eq!(
        failed_checks(&mut fake),
        vec![Check::TwoSignaturesVerify, Check::ReopenedKeySigns]
    );
}

#[test]
fn a_provider_that_does_not_ask_for_the_second_signature_fails_the_presence_check() {
    let mut fake = Fake::with(|fake| fake.forgets_presence_after_first = true);
    assert_eq!(
        failed_checks(&mut fake),
        vec![Check::EachSignatureAskedPresence, Check::ReopenedKeySigns]
    );
}

#[test]
fn a_provider_that_signs_without_asking_when_told_not_to_ask_fails_the_silent_check() {
    let mut fake = Fake::with(|fake| fake.signs_silently = true);
    assert_eq!(
        failed_checks(&mut fake),
        vec![Check::SilentAttemptMakesNoSignature]
    );
}

#[test]
fn a_provider_that_signs_after_a_cancellation_fails_the_cancellation_check() {
    let mut fake = Fake::with(|fake| fake.ignores_cancel = true);
    assert_eq!(
        failed_checks(&mut fake),
        vec![Check::CancellationMakesNoSignature]
    );
}

#[test]
fn a_key_that_reopens_as_another_key_fails_the_reopen_check() {
    let mut fake = Fake::with(|fake| fake.reopens_as_another_key = true);
    assert_eq!(failed_checks(&mut fake), vec![Check::ReopenedKeySigns]);
}

#[test]
fn a_key_that_still_signs_after_it_was_lost_fails_the_loss_check() {
    let mut fake = Fake::with(|fake| fake.keeps_key_after_loss = true);
    assert_eq!(failed_checks(&mut fake), vec![Check::KeyLossIsReported]);
}

#[test]
fn the_record_names_versions_and_the_public_key_and_holds_no_private_scalar() {
    let record = run_qualification(&mut Fake::default());
    let json = record.to_json();
    assert!(json.contains("ExampleOS 1.0") && json.contains("Example provider 2.0"));
    assert!(json.contains(&public(&signing_key(KEY)).encoded()));
    assert!(json.contains("\"check\": \"two-signatures-verify\""));
    assert!(json.ends_with("}\n"));
    let secret_hex: String = signing_key(KEY)
        .to_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert!(
        !json.contains(&secret_hex),
        "the private scalar is in the record"
    );
}

#[test]
fn the_record_is_written_to_the_file_named() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("qualification-record");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("record.json");
    let record = run_qualification(&mut Fake::default());
    write_record(&path, &record).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), record.to_json());
}
