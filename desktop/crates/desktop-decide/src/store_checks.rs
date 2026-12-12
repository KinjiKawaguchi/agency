//! The key store's part of the qualification run: what the app relies on when it keeps a key between runs, asked of
//! the platform's store on the machine. A key is made through `make_device_key` and found again through
//! `open_device_key`, the two steps the app itself takes, so that what they answer is what the machine answered.
//!
//! The run uses one name, the reference of a scope that no account has, and leaves no key under it. A key that is
//! already under the name is not touched: the run stops there and says so.
use crate::keys::{KeyBook, KeyScope};
use crate::lifetime::{KeyStore, StoreFailure, make_device_key, open_device_key};
use crate::qualification::{Check, Finding, Verdict};

const STORE_CHECKS: [Check; 5] = [
    Check::StoreOpensNothingForAMissingName,
    Check::StoreMakesAKeyThatQualifies,
    Check::StoreReopensTheSameKey,
    Check::StoreNeverReplacesAKey,
    Check::StoreDeletesTheKey,
];

fn finding(check: Check, verdict: Verdict) -> Finding {
    Finding { check, verdict }
}

fn failed(detail: impl Into<String>) -> Verdict {
    Verdict::Failed(detail.into())
}

/// The checks from `done` on, which did not run.
fn not_run_from(done: usize) -> Vec<Finding> {
    STORE_CHECKS[done..]
        .iter()
        .map(|check| finding(*check, Verdict::NotRun))
        .collect()
}

/// Runs the store's checks under `scope`'s reference and records the answers. The key it makes is deleted at the end,
/// whatever the checks found.
pub fn run<S: KeyStore>(store: &mut S, scope: &KeyScope) -> Vec<Finding> {
    let reference = scope.reference();
    let opening = match store.open(&reference) {
        Err(StoreFailure::Missing) => Verdict::Passed,
        Ok(_) => failed("a key is already under the name: it was not touched"),
        Err(other) => failed(format!("a missing name answered {other:?}")),
    };
    let mut findings = vec![finding(STORE_CHECKS[0], opening.clone())];
    if opening != Verdict::Passed {
        findings.extend(not_run_from(1));
        return findings;
    }
    let book = match make_device_key(store, &KeyBook::default(), scope) {
        Ok((book, _)) => book,
        Err(unavailable) => {
            let verdict = failed(format!("no key was made: {unavailable:?}"));
            findings.push(finding(STORE_CHECKS[1], verdict));
            findings.extend(not_run_from(2));
            return findings;
        }
    };
    findings.push(finding(STORE_CHECKS[1], Verdict::Passed));
    findings.push(finding(STORE_CHECKS[2], reopens(store, &book, scope)));
    findings.push(finding(
        STORE_CHECKS[3],
        never_replaces(store, &book, scope),
    ));
    findings.push(finding(STORE_CHECKS[4], deletes(store, &reference)));
    findings
}

/// The key opens again as the book kept it: `open_device_key` refuses a key whose public key is not the one the book
/// has, so a store that answers another key is `Changed` here.
fn reopens<S: KeyStore>(store: &mut S, book: &KeyBook, scope: &KeyScope) -> Verdict {
    match open_device_key(store, book, scope) {
        Ok(_) => Verdict::Passed,
        Err(unavailable) => failed(format!("the key did not open again: {unavailable:?}")),
    }
}

fn never_replaces<S: KeyStore>(store: &mut S, book: &KeyBook, scope: &KeyScope) -> Verdict {
    match store.create(&scope.reference()) {
        Err(StoreFailure::Exists) => {}
        Err(other) => return failed(format!("a name that has a key answered {other:?}")),
        Ok(_) => return failed("a key was made over the one under the name"),
    }
    match open_device_key(store, book, scope) {
        Ok(_) => Verdict::Passed,
        Err(unavailable) => failed(format!(
            "the key did not open after the refusal: {unavailable:?}"
        )),
    }
}

fn deletes<S: KeyStore>(store: &mut S, reference: &str) -> Verdict {
    store.delete(reference);
    match store.open(reference) {
        Err(StoreFailure::Missing) => Verdict::Passed,
        Ok(_) => failed("the key is still under the name after it was deleted"),
        Err(other) => failed(format!("a deleted name answered {other:?}")),
    }
}
