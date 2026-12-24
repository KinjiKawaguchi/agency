//! P11 of #2138 on a real machine: the key store's part of the qualification run asks the platform's store for what the
//! app relies on, and passes only a store that holds up under every step. Here it runs against a store in memory with
//! one fault at a time; what the Windows store answers is what the run on a physical machine records.
mod support;

use desktop_decide::{
    Check, Finding, HeldKey, KeyScope, KeyStore, ProviderFacts, ProviderKind, Record, StoreFailure,
    Verdict, Versions, run_store_checks,
};
use support::{Answer, FakeStore, RecordingProvider, id, public, signing_key};

fn scope() -> KeyScope {
    KeyScope::new("qualification.invalid", id("qualification"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fault {
    None,
    /// Opening a name that has a key answers a key with another public key.
    AnswersAnotherKey,
    /// Making a key over a name that has one replaces it and answers the new key.
    ReplacesOnCreate,
    /// Making a key over a name that has one answers the key that is there, as if it had been made.
    AnswersMadeForAKeyThatIsThere,
    /// Deleting leaves the key.
    KeepsOnDelete,
    /// A name with no key answers an error other than the missing key.
    FailsOnMissing,
}

/// The store in memory, with one fault.
struct FaultyStore {
    inner: FakeStore,
    fault: Fault,
}

impl FaultyStore {
    fn new(fault: Fault) -> Self {
        Self {
            inner: FakeStore::new(),
            fault,
        }
    }
}

impl KeyStore for FaultyStore {
    type Key = RecordingProvider;

    fn open(&mut self, reference: &str) -> Result<HeldKey<RecordingProvider>, StoreFailure> {
        let held = self.inner.open(reference);
        match (self.fault, held) {
            (Fault::AnswersAnotherKey, Ok(held)) => Ok(HeldKey {
                key: RecordingProvider::new(1, Answer::Low),
                public: public(&signing_key(1)),
                facts: held.facts,
            }),
            (Fault::FailsOnMissing, Err(StoreFailure::Missing)) => Err(StoreFailure::Failed),
            (_, held) => held,
        }
    }

    fn create(&mut self, reference: &str) -> Result<HeldKey<RecordingProvider>, StoreFailure> {
        if self.fault == Fault::ReplacesOnCreate {
            self.inner.keys.remove(reference);
        }
        if self.fault == Fault::AnswersMadeForAKeyThatIsThere
            && self.inner.keys.contains_key(reference)
        {
            return self.inner.open(reference);
        }
        self.inner.create(reference)
    }

    fn delete(&mut self, reference: &str) {
        if self.fault != Fault::KeepsOnDelete {
            self.inner.delete(reference);
        }
    }
}

const CHECKS: [Check; 5] = [
    Check::StoreOpensNothingForAMissingName,
    Check::StoreMakesAKeyThatQualifies,
    Check::StoreReopensTheSameKey,
    Check::StoreNeverReplacesAKey,
    Check::StoreDeletesTheKey,
];

fn run(store: &mut FaultyStore) -> Vec<Finding> {
    run_store_checks(store, &scope())
}

fn verdicts(findings: &[Finding]) -> Vec<&Verdict> {
    findings.iter().map(|finding| &finding.verdict).collect()
}

fn is_failed(verdict: &Verdict) -> bool {
    matches!(verdict, Verdict::Failed(_))
}

#[test]
fn a_store_that_holds_up_passes_every_check_in_order_and_keeps_nothing() {
    let mut store = FaultyStore::new(Fault::None);
    let findings = run(&mut store);
    let checks: Vec<Check> = findings.iter().map(|finding| finding.check).collect();
    assert_eq!(checks, CHECKS);
    assert_eq!(verdicts(&findings), vec![&Verdict::Passed; 5]);
    assert!(store.inner.keys.is_empty(), "the run leaves no key");
}

#[test]
fn a_key_that_is_already_under_the_name_is_not_touched_and_the_run_stops() {
    let mut store = FaultyStore::new(Fault::None);
    store.inner = FakeStore::new().with_key(&scope().reference(), 42, support::GOOD_FACTS);
    let findings = run(&mut store);
    assert!(is_failed(&findings[0].verdict));
    assert_eq!(verdicts(&findings)[1..], vec![&Verdict::NotRun; 4]);
    assert_eq!(store.inner.keys.len(), 1, "the key is still there");
    assert_eq!(
        store.inner.calls,
        vec![support::Call::Open(scope().reference())],
        "the run only opened"
    );
}

#[test]
fn a_missing_name_that_answers_an_error_fails_the_first_check_and_stops() {
    let mut store = FaultyStore::new(Fault::FailsOnMissing);
    let findings = run(&mut store);
    assert!(is_failed(&findings[0].verdict));
    assert_eq!(verdicts(&findings)[1..], vec![&Verdict::NotRun; 4]);
    assert!(
        !store
            .inner
            .calls
            .iter()
            .any(|call| matches!(call, support::Call::Create(_))),
        "no key is made after that"
    );
}

#[test]
fn a_key_the_app_would_refuse_fails_the_second_check_leaves_no_key_and_stops() {
    let mut store = FaultyStore::new(Fault::None);
    store.inner.made_facts = ProviderFacts {
        provider: ProviderKind::Software,
        ..support::GOOD_FACTS
    };
    let findings = run(&mut store);
    assert_eq!(findings[0].verdict, Verdict::Passed);
    assert!(is_failed(&findings[1].verdict));
    assert_eq!(verdicts(&findings)[2..], vec![&Verdict::NotRun; 3]);
    assert!(store.inner.keys.is_empty(), "the refused key was deleted");
}

#[test]
fn a_store_that_answers_another_key_fails_the_checks_that_reopen_it() {
    let mut store = FaultyStore::new(Fault::AnswersAnotherKey);
    let findings = run(&mut store);
    assert_eq!(findings[1].verdict, Verdict::Passed);
    assert!(is_failed(&findings[2].verdict));
    assert!(is_failed(&findings[3].verdict));
}

#[test]
fn a_store_that_replaces_a_key_over_its_name_fails_the_fourth_check_and_still_deletes() {
    let mut store = FaultyStore::new(Fault::ReplacesOnCreate);
    let findings = run(&mut store);
    assert_eq!(findings[2].verdict, Verdict::Passed);
    assert!(is_failed(&findings[3].verdict));
    assert_eq!(findings[4].verdict, Verdict::Passed);
    assert!(store.inner.keys.is_empty(), "the run leaves no key");
}

#[test]
fn a_store_that_answers_made_for_a_name_that_has_a_key_fails_the_fourth_check() {
    let mut store = FaultyStore::new(Fault::AnswersMadeForAKeyThatIsThere);
    let findings = run(&mut store);
    assert_eq!(findings[2].verdict, Verdict::Passed);
    assert!(is_failed(&findings[3].verdict));
    assert_eq!(findings[4].verdict, Verdict::Passed);
}

#[test]
fn a_store_that_keeps_a_deleted_key_fails_the_last_check() {
    let mut store = FaultyStore::new(Fault::KeepsOnDelete);
    let findings = run(&mut store);
    assert_eq!(verdicts(&findings)[..4], vec![&Verdict::Passed; 4]);
    assert!(is_failed(&findings[4].verdict));
}

#[test]
fn the_run_touches_no_name_but_its_own() {
    let mut store = FaultyStore::new(Fault::None);
    run(&mut store);
    let reference = scope().reference();
    assert!(store.inner.calls.iter().all(|call| match call {
        support::Call::Open(name) | support::Call::Create(name) | support::Call::Delete(name) =>
            *name == reference,
    }));
}

#[test]
fn the_record_names_each_check_in_words_a_reader_can_search_for() {
    let names: Vec<String> = CHECKS
        .iter()
        .map(|check| serde_json::to_string(check).expect("a check is plain data"))
        .collect();
    assert_eq!(
        names,
        [
            "\"store-opens-nothing-for-a-missing-name\"",
            "\"store-makes-a-key-that-qualifies\"",
            "\"store-reopens-the-same-key\"",
            "\"store-never-replaces-a-key\"",
            "\"store-deletes-the-key\"",
        ]
    );
}

#[test]
fn a_record_holds_the_store_checks_after_its_own_and_qualifies_only_if_all_passed() {
    let own = Finding {
        check: Check::PolicyAccepted,
        verdict: Verdict::Passed,
    };
    let record = |verdict| {
        let base = Record {
            versions: Versions {
                os: "os".into(),
                provider: "provider".into(),
            },
            public_key: "p256:key".into(),
            machine_key: None,
            checks: vec![own.clone()],
        };
        base.with_checks(vec![Finding {
            check: Check::StoreDeletesTheKey,
            verdict,
        }])
    };
    let passed = record(Verdict::Passed);
    let checks: Vec<Check> = passed.checks.iter().map(|finding| finding.check).collect();
    assert_eq!(checks, [Check::PolicyAccepted, Check::StoreDeletesTheKey]);
    assert!(passed.is_qualified());
    assert!(!record(Verdict::Failed("x".into())).is_qualified());
    assert!(!record(Verdict::NotRun).is_qualified());
}
