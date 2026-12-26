//! What `agency status` says about a store file that is there and cannot be read: which one, and what to do with it,
//! since every request that needs it is answered "could not keep" until it is mended.
use agency_core::outbox::pending;
use agency_core::Node;
use agency_proto::{EnvelopeId, Id};

/// What to do with a file the node cannot read. It names the file in its own words and never writes over it.
const WHAT_TO_DO: &str = "move that file out of the data directory, or put a good copy back; the node never writes over it, so until then a decision cannot be kept";

/// What to do with a file the node cannot read that a sign-in or a change of keys needs.
const WHAT_TO_DO_FOR_CHANGES: &str = "move that file out of the data directory, or put a good copy back; the node never writes over it, so until then what needs it fails";

/// What to do with the record of broken rules when the node cannot read it.
const WHAT_TO_DO_FOR_RULES: &str = "move that file out of the data directory, or put a good copy back; the node never writes over it, so until then no broken rule notifies or files a request";

/// One line for a store file that cannot be read.
fn unreadable_line(what: &str, error: &agency_core::Error) -> String {
    format!("The {what} could not be read: {error}; {WHAT_TO_DO}")
}

/// One line for such a file that cannot be read.
fn unreadable_changes_line(what: &str, error: &agency_core::Error) -> String {
    format!("The {what} could not be read: {error}; {WHAT_TO_DO_FOR_CHANGES}")
}

/// A line for each of the claim links and guest records that cannot be read.
fn unreadable_sign_in_files(node: &Node) -> Vec<String> {
    let store = node.store();
    let mut lines = vec![];
    if let Err(error) = store.claims() {
        lines.push(unreadable_changes_line("claim links", &error));
    }
    if let Err(error) = store.guests() {
        lines.push(unreadable_changes_line("guest records", &error));
    }
    lines
}

/// A line for each of the files the node keeps about the keys of units (the units whose keys it suspended, and the marks
/// of each org) that cannot be read.
fn unreadable_key_files(node: &Node) -> Vec<String> {
    let store = node.store();
    let mut lines = vec![];
    if let Ok(org) = Id::parse("probe") {
        if let Err(error) = store.suspended_unit_keys(&org) {
            lines.push(unreadable_changes_line(
                "record of suspended unit keys",
                &error,
            ));
        }
    }
    // Orgs that cannot be read are said once, by `agency status`'s own line ("The orgs could not be read"): the marks of
    // each are checked once they can be.
    for doc in store.read_orgs().unwrap_or_default() {
        if let Err(error) = store.unit_marks(&doc.body.org) {
            lines.push(unreadable_changes_line(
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
        say(
            "record of task changes",
            store
                .last_task_change(&ticket, &ticket, "assign", "probe")
                .map(|_| ()),
        );
    }
    if let Err(error) = store.rule_breakings() {
        lines.push(format!(
            "The record of broken rules could not be read: {error}; {WHAT_TO_DO_FOR_RULES}"
        ));
    }
    lines.extend(unreadable_key_files(node));
    lines.extend(unreadable_sign_in_files(node));
    lines
}
