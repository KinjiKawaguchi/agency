//! P16 of #2138: the app opens or makes a key only on a machine whose own qualification record passed every check. The
//! record is read before the store or the book is asked for the pair's key, however good the facts of that key are.
mod support;

use desktop_decide::{
    BookFailure, BookStore, Check, Finding, KeyBook, KeyRecord, KeyScope, NotStarted,
    ProviderFacts, ProviderKind, Record, Verdict, is_machine_qualified, keep_machine_key,
    machine_reference, retract_machine_key, start_device_key,
};
use proptest::prelude::*;
use support::{
    Call, FakeStore, GOOD_FACTS, MACHINE_KEY, Records, id, passed_record, public, signing_key,
};

fn scope() -> KeyScope {
    KeyScope::new("https://node.example", id("alice"))
}

/// A book that keeps the pair's key 7, and counts what it is asked.
struct Books {
    book: KeyBook,
    asked: usize,
}

impl Books {
    fn keeping_a_key() -> Self {
        let record = KeyRecord::loaded(scope().reference(), public(&signing_key(7)), true);
        Self {
            book: KeyBook::default().with_new(scope(), record).unwrap(),
            asked: 0,
        }
    }

    fn empty() -> Self {
        Self {
            book: KeyBook::default(),
            asked: 0,
        }
    }
}

impl BookStore for Books {
    fn load(&mut self) -> Result<KeyBook, BookFailure> {
        self.asked += 1;
        Ok(self.book.clone())
    }

    fn swap(&mut self, _: &KeyBook, new: &KeyBook) -> Result<(), BookFailure> {
        self.asked += 1;
        self.book = new.clone();
        Ok(())
    }
}

/// The store of a qualified machine that holds the pair's key too: each key with facts that `qualify` accepts.
fn machine_store() -> FakeStore {
    FakeStore::new()
        .with_key(&machine_reference(), MACHINE_KEY, GOOD_FACTS)
        .with_key(&scope().reference(), 7, GOOD_FACTS)
}

fn is_qualified(store: &mut FakeStore, record: Option<Record>) -> bool {
    is_machine_qualified(store, &mut Records::of(record))
}

/// The checks of a run before its last step, all passed.
fn run_record() -> Record {
    let record = passed_record();
    Record {
        machine_key: None,
        checks: record.checks[..Check::ALL.len() - 1].to_vec(),
        ..record
    }
}

#[test]
fn a_machine_with_no_record_opens_and_makes_no_key_even_one_that_qualifies() {
    for mut books in [Books::keeping_a_key(), Books::empty()] {
        let mut store = machine_store();
        let mut records = Records::of(None);
        let started = start_device_key(&mut store, &mut books, &mut records, &scope());
        assert_eq!(started.err(), Some(NotStarted::MachineNotQualified));
        assert_eq!(records.reads, 1);
        assert!(store.calls.is_empty(), "the store is not asked for a key");
        assert_eq!(books.asked, 0, "the book is not read");
    }
}

#[test]
fn a_qualified_machine_opens_the_pairs_key_after_its_own() {
    let mut store = machine_store();
    let mut records = Records::of(Some(passed_record()));
    let key = start_device_key(
        &mut store,
        &mut Books::keeping_a_key(),
        &mut records,
        &scope(),
    )
    .expect("the machine is qualified");
    assert_eq!(key.public(), &public(&signing_key(7)));
    assert_eq!(
        store.calls,
        [
            Call::Open(machine_reference()),
            Call::Open(scope().reference())
        ]
    );
}

#[test]
fn a_record_carried_from_another_machine_qualifies_nothing() {
    let elsewhere = FakeStore::new().with_key(&machine_reference(), MACHINE_KEY + 1, GOOD_FACTS);
    for mut store in [FakeStore::new(), elsewhere] {
        assert!(!is_qualified(&mut store, Some(passed_record())));
    }
    assert!(is_qualified(&mut machine_store(), Some(passed_record())));
}

#[test]
fn a_record_that_names_no_machine_key_qualifies_nothing() {
    let record = Record {
        machine_key: None,
        ..passed_record()
    };
    assert!(!is_qualified(&mut machine_store(), Some(record)));
}

#[test]
fn a_record_with_a_check_missing_twice_failed_or_not_run_qualifies_nothing() {
    for index in 0..Check::ALL.len() {
        let mut missing = passed_record();
        missing.checks.remove(index);
        assert!(!is_qualified(&mut machine_store(), Some(missing)));
        for verdict in [Verdict::Failed("x".into()), Verdict::NotRun] {
            let mut record = passed_record();
            record.checks[index].verdict = verdict;
            assert!(!is_qualified(&mut machine_store(), Some(record)));
        }
    }
    let mut twice = passed_record();
    twice.checks.push(twice.checks[0].clone());
    assert!(!is_qualified(&mut machine_store(), Some(twice)));
    let empty = Record {
        checks: Vec::new(),
        ..passed_record()
    };
    assert!(!is_qualified(&mut machine_store(), Some(empty)));
}

/// A new check has to be added to `Check::ALL`: this match does not compile without it, and its place must be the next.
#[test]
fn every_check_is_among_all() {
    for (index, check) in Check::ALL.into_iter().enumerate() {
        let place = match check {
            Check::PolicyAccepted => 0,
            Check::PrivateExportRefused => 1,
            Check::TwoSignaturesVerify => 2,
            Check::EachSignatureAskedPresence => 3,
            Check::CancellationMakesNoSignature => 4,
            Check::SilentAttemptMakesNoSignature => 5,
            Check::ReopenedKeySigns => 6,
            Check::KeyLossIsReported => 7,
            Check::StoreOpensNothingForAMissingName => 8,
            Check::StoreMakesAKeyThatQualifies => 9,
            Check::StoreReopensTheSameKey => 10,
            Check::StoreNeverReplacesAKey => 11,
            Check::StoreDeletesTheKey => 12,
            Check::MachineKeyIsKept => 13,
        };
        assert_eq!(place, index);
    }
}

#[test]
fn a_run_that_passed_leaves_the_machines_key_and_its_record_qualifies_the_machine() {
    let mut store = FakeStore::new();
    let record = keep_machine_key(&mut store, &run_record());
    assert!(record.has_passed_every_check(), "{record:?}");
    assert!(store.keys.contains_key(&machine_reference()));
    let read_back: Record = serde_json::from_str(&record.to_json()).expect("a record reads back");
    assert_eq!(read_back, record);
    assert!(is_qualified(&mut store, Some(read_back)));
}

#[test]
fn a_run_with_a_failed_check_leaves_no_machine_key() {
    let mut failed = run_record();
    failed.checks[2].verdict = Verdict::Failed("x".into());
    let mut store = FakeStore::new();
    let record = keep_machine_key(&mut store, &failed);
    assert_eq!(record.machine_key, None);
    assert_eq!(
        record.checks.last(),
        Some(&Finding {
            check: Check::MachineKeyIsKept,
            verdict: Verdict::NotRun
        })
    );
    assert!(store.calls.is_empty());
}

#[test]
fn a_machine_key_that_the_app_would_refuse_fails_the_run() {
    let mut store = FakeStore::new();
    store.made_facts = ProviderFacts {
        provider: ProviderKind::Software,
        ..GOOD_FACTS
    };
    let record = keep_machine_key(&mut store, &run_record());
    assert!(!record.is_qualified());
    assert_eq!(record.machine_key, None);
    assert!(store.keys.is_empty());
}

#[test]
fn a_new_run_takes_the_qualification_of_the_earlier_one_back() {
    let mut store = machine_store();
    assert!(is_qualified(&mut store, Some(passed_record())));
    retract_machine_key(&mut store);
    assert!(!is_qualified(&mut store, Some(passed_record())));
    assert!(
        store.keys.contains_key(&scope().reference()),
        "the person's key is not touched"
    );
}

fn verdict() -> impl Strategy<Value = Verdict> {
    prop_oneof![
        8 => Just(Verdict::Passed),
        1 => Just(Verdict::NotRun),
        1 => ".{0,8}".prop_map(Verdict::Failed),
    ]
}

/// Any findings, from whole runs with one verdict changed to lists with checks missing, twice or out of order.
fn findings() -> impl Strategy<Value = Vec<Finding>> {
    let any = proptest::collection::vec((0..Check::ALL.len(), verdict()), 0..18);
    let whole = Just((0..Check::ALL.len()).collect::<Vec<_>>())
        .prop_shuffle()
        .prop_flat_map(|order| {
            let verdicts = proptest::collection::vec(verdict(), order.len());
            verdicts.prop_map(move |verdicts| order.iter().copied().zip(verdicts).collect())
        });
    prop_oneof![any, whole].prop_map(|list: Vec<(usize, Verdict)>| {
        list.into_iter()
            .map(|(index, verdict)| Finding {
                check: Check::ALL[index],
                verdict,
            })
            .collect()
    })
}

proptest! {
    /// Over any record and any store: a key starts exactly when each check is there once and passed, and the store holds
    /// the key the record names. The expected answer counts the findings and does not call the record's own judgement.
    #[test]
    fn a_key_starts_only_with_a_whole_passed_record_of_this_machine(
        checks in findings(),
        named in proptest::option::weighted(0.8, 200u8..202),
        held in proptest::option::weighted(0.8, 200u8..202),
    ) {
        let is_whole = Check::ALL.iter().all(|check| {
            checks.iter().filter(|finding| finding.check == *check).count() == 1
        });
        let is_passed = checks.iter().all(|finding| finding.verdict == Verdict::Passed);
        let expected = is_whole && is_passed && named.is_some() && named == held;
        let record = Record {
            checks,
            machine_key: named.map(|byte| public(&signing_key(byte)).encoded()),
            ..passed_record()
        };
        let mut store = FakeStore::new().with_key(&scope().reference(), 7, GOOD_FACTS);
        if let Some(byte) = held {
            store = store.with_key(&machine_reference(), byte, GOOD_FACTS);
        }
        let mut records = Records::of(Some(record));
        let started =
            start_device_key(&mut store, &mut Books::keeping_a_key(), &mut records, &scope());
        prop_assert_eq!(started.is_ok(), expected);
        prop_assert_eq!(store.calls.contains(&Call::Open(scope().reference())), expected);
    }
}
