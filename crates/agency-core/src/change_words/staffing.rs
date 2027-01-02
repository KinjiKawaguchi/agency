//! Seats, external parties and agents, in words: each thing of one that changed in a line of its own. An agent's job, brief
//! and what it runs on are in `settings`.
use super::entries::{unit_field, Entry, List};
use super::places::put_in;
use super::Change;
use agency_proto::history::ChangeSubject;
use agency_proto::org_units::Agent;
use agency_proto::seat::{External, Seat};
use agency_proto::OrgDefinition;

pub(super) fn staffing_changes(
    before: &OrgDefinition,
    after: &OrgDefinition,
    changes: &mut Vec<Change>,
) {
    let both = [before, after];
    let seats = List {
        kind: "seat",
        about: ChangeSubject::Seat,
        id_of: |one: &Seat| &one.id,
        label_of: |one: &Seat| &one.label,
    };
    seats.compare(
        &before.seats,
        &after.seats,
        |fields, seat| put_in(fields, after, after.seat_unit(seat).as_ref()),
        |entry, seat| {
            let answered = entry.first_answered(after, &seat.relays);
            let asked = entry.asked(&[], &seat.ask_about);
            [answered, asked].into_iter().flatten().collect()
        },
        |entry, was, now| seat_lines(entry, both, was, now),
        changes,
    );
    let externals = List {
        kind: "external party",
        about: ChangeSubject::ExternalParty,
        id_of: |one: &External| &one.id,
        label_of: |one: &External| &one.label,
    };
    externals.compare(
        &before.externals,
        &after.externals,
        |fields, _| fields,
        |entry, party| {
            let answered = entry.first_answered(after, &party.relays);
            let adder = entry.added_by(after, None, party.added_by());
            let asked = entry.asked(&[], &party.ask_about);
            [answered, adder, asked].into_iter().flatten().collect()
        },
        |entry, was, now| external_lines(entry, both, was, now),
        changes,
    );
    let agents = List {
        kind: "agent",
        about: ChangeSubject::Agent,
        id_of: |one: &Agent| &one.id,
        label_of: |one: &Agent| &one.label,
    };
    agents.compare(
        before.agents(),
        after.agents(),
        |fields, agent| put_in(fields, after, agent.unit.as_ref()),
        |entry, agent| {
            let adder = entry.added_by(after, None, agent.added_by());
            adder.into_iter().collect()
        },
        |entry, was, now| agent_lines(entry, both, was, now),
        changes,
    );
}

fn seat_lines(entry: &Entry, both: [&OrgDefinition; 2], was: &Seat, now: &Seat) -> Vec<Change> {
    let [before, after] = both;
    let said = ["relays", "label", "askAbout", unit_field(after)];
    [
        entry.answered(both, &was.relays, &now.relays),
        entry.moved(
            both,
            before.seat_unit(was).as_ref(),
            after.seat_unit(now).as_ref(),
        ),
        entry.renamed(&was.label, &now.label),
        entry.asked(&was.ask_about, &now.ask_about),
        entry.beside(&said, was, now),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn external_lines(
    entry: &Entry,
    both: [&OrgDefinition; 2],
    was: &External,
    now: &External,
) -> Vec<Change> {
    let said = ["relays", "addedBy", "label", "askAbout"];
    [
        entry.answered(both, &was.relays, &now.relays),
        entry.added_by(both[1], was.added_by(), now.added_by()),
        entry.renamed(&was.label, &now.label),
        entry.asked(&was.ask_about, &now.ask_about),
        entry.beside(&said, was, now),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn agent_lines(entry: &Entry, both: [&OrgDefinition; 2], was: &Agent, now: &Agent) -> Vec<Change> {
    let said = ["addedBy", "unit", "label", "job", "brief", "runsOn"];
    [
        entry.added_by(both[1], was.added_by(), now.added_by()),
        entry.moved(both, was.unit.as_ref(), now.unit.as_ref()),
        entry.renamed(&was.label, &now.label),
        entry.beside(&said, was, now),
    ]
    .into_iter()
    .flatten()
    .collect()
}
