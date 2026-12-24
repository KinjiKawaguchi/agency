//! Whether this machine is qualified: the record its qualification run left is read before the app opens or makes a key
//! (`docs/desktop-signing.md`, "The machine's own record"; P16 of #2138). A key that `qualify` accepts says what the
//! provider reports; only the run shows that the provider holds to it, so the app signs on no machine without the run.
//!
//! The record is a file and a file can be carried to another machine (`%APPDATA%` roams), so the run ends by making a key
//! that stays in the platform's store and naming its public key in the record. The record counts only where the store
//! opens that key: the platform's provider cannot open it on another machine. The key signs nothing.
//!
//! What this does not show: a program that runs as the person can write a record and make the key itself. The record
//! keeps the app from signing where nobody ran the qualification; it is no attestation to the node.
use crate::keys::{KeyBook, KeyScope};
use crate::lifetime::{KeyStore, make_device_key};
use crate::qualification::{Check, Finding, Record, Verdict};
use agency_proto::Id;

/// Where the machine's record is kept: the file in the app's directory, or a fake in tests. None when there is no record,
/// or none that can be read whole.
pub trait QualificationRecords {
    fn load(&mut self) -> Option<Record>;
}

/// The pair whose name the machine's key has: a node that cannot exist, so no account's key ever has the name.
fn machine_scope() -> KeyScope {
    let account = Id::parse("machine").expect("the name of the machine's account is an id");
    KeyScope::new("qualification.invalid", account)
}

/// The name the platform's store keeps the machine's key under.
pub fn machine_reference() -> String {
    machine_scope().reference()
}

/// Deletes the machine's key of an earlier run. A run starts with this, so that the record of an earlier run no longer
/// qualifies the machine, whatever becomes of this one.
pub fn retract_machine_key<S: KeyStore>(store: &mut S) {
    store.delete(&machine_reference());
}

/// The record with the run's last step: when every check so far passed, the machine's key is made, left in the store and
/// named in the record. A record with a check that did not pass gets no key.
pub fn keep_machine_key<S: KeyStore>(store: &mut S, record: &Record) -> Record {
    let (verdict, machine_key) = if record.is_qualified() {
        match make_device_key(store, &KeyBook::default(), &machine_scope()) {
            Ok((_, key)) => (Verdict::Passed, Some(key.public().encoded())),
            Err(why) => (Verdict::Failed(format!("no key was made: {why:?}")), None),
        }
    } else {
        (Verdict::NotRun, None)
    };
    let finding = Finding {
        check: Check::MachineKeyIsKept,
        verdict,
    };
    Record {
        machine_key,
        ..record.with_checks(vec![finding])
    }
}

/// Whether the machine's record qualifies it: every check there is passed, and the store of this machine opens the key the
/// record names. No record, a record of an earlier list of checks, and a record of another machine qualify nothing.
pub fn is_machine_qualified<S: KeyStore>(
    store: &mut S,
    records: &mut dyn QualificationRecords,
) -> bool {
    let Some(record) = records.load() else {
        return false;
    };
    if !record.has_passed_every_check() {
        return false;
    }
    let Some(named) = record.machine_key else {
        return false;
    };
    store
        .open(&machine_reference())
        .is_ok_and(|held| held.public.encoded() == named)
}
