//! What `agency status` says about a store file that is there and cannot be read: which one, and what to do with it,
//! since every request that needs it is answered "could not keep" until it is mended.
use agency_core::outbox::pending;
use agency_core::Node;
use agency_proto::{EnvelopeId, Id};

/// What to do with a file the node cannot read. It names the file in its own words and never writes over it.
const WHAT_TO_DO: &str = "move that file out of the data directory, or put a good copy back; the node never writes over it, so until then a decision cannot be kept";

/// What to do with a file of an org's keys or marks the node cannot read.
const WHAT_TO_DO_FOR_KEYS: &str = "move that file out of the data directory, or put a good copy back; the node never writes over it, so until then a change that needs it fails";

/// One line for a store file that cannot be read.
fn unreadable_line(what: &str, error: &agency_core::Error) -> String {
    format!("The {what} could not be read: {error}; {WHAT_TO_DO}")
}

/// One line for a file about the keys of units that cannot be read.
fn unreadable_keys_line(what: &str, error: &agency_core::Error) -> String {
    format!("The {what} could not be read: {error}; {WHAT_TO_DO_FOR_KEYS}")
}

/// A line for each of the files the node keeps about the keys of units (the units whose keys it suspended, and the marks
/// of each org) that cannot be read.
fn unreadable_key_files(node: &Node) -> Vec<String> {
    let store = node.store();
    let mut lines = vec![];
    if let Ok(org) = Id::parse("probe") {
        if let Err(error) = store.suspended_unit_keys(&org) {
            lines.push(unreadable_keys_line(
                "record of suspended unit keys",
                &error,
            ));
        }
    }
    for doc in store.read_orgs().unwrap_or_default() {
        if let Err(error) = store.unit_marks(&doc.body.org) {
            lines.push(unreadable_keys_line(
                &format!("record of unit marks of {}", doc.body.org),
                &error,
            ));
        }
    }
    lines
}

/// A line for each of the files a decision or a message is kept through (the decision log, the outbox, the ids of the
/// decisions applied and of the messages taken, and the last priority of each ticket) that cannot be read; none when
/// all can.
pub fn unreadable_lines(node: &Node) -> Vec<String> {
    let probe = EnvelopeId::from_bytes([0; 16]);
    let store = node.store();
    let mut lines = vec![];
    let mut say = |what: &str, result: Result<(), agency_core::Error>| {
        if let Err(error) = result {
            lines.push(unreadable_line(what, &error));
        }
    };
    say("decision log", store.recent_decisions(1).map(|_| ()));
    say("outbox", pending(node).map(|_| ()));
    say(
        "record of applied decisions",
        store.is_applied(&probe).map(|_| ()),
    );
    say(
        "record of taken messages",
        store.is_message_taken(&probe).map(|_| ()),
    );
    if let Ok(ticket) = Id::parse("probe") {
        say(
            "record of priorities",
            store
                .last_prioritized(&ticket, &ticket, "probe")
                .map(|_| ()),
        );
    }
    lines.extend(unreadable_key_files(node));
    lines
}
