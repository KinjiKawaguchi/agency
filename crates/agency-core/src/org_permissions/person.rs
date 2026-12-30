//! Authority on served teams. No request, ticket or runtime name leaves this read.
use super::{Lines, Team};
use crate::conversations::accept;
use crate::{
    agent_keys, guest_reads, priorities, strict_records, task_changes, tickets, usage, views,
};
use agency_proto::org_permissions::{PermissionAction::*, PermissionLine, PermissionRule::*};
use agency_proto::{Custody, Id, Person, TeamView};
use std::collections::BTreeSet;

pub(super) async fn lines(team: &Team<'_>, person: &Person) -> Lines {
    let mut out = Lines::default();
    let view = team
        .node
        .runtime()
        .view(&team.hosted)
        .await
        .ok()
        .and_then(|view| views::check_view(view, &team.body.org, &team.hosted.team).ok());
    let tickets = team.tickets().await;
    if !person.is_hosted() {
        // These scopes describe the team's signed reads. A guest holds no account key.
        if view.is_some() {
            out.see
                .push(team.line(ReadTeam, Member, views::reads_full_view(person.role)));
        }
        if tickets.is_some() {
            out.see.push(team.line(
                ReadTickets,
                Member,
                tickets::check_reader(person.role).is_ok(),
            ));
        }
        out.see
            .push(team.line(ReadUsage, Member, usage::check_reader(person.role).is_ok()));
    }
    if let Some((view, _)) = view {
        requests(team, person, &mut out);
        if !person.is_hosted() {
            out.work.extend(messages(team, person, &view));
        }
    }
    if let Some(tickets) = tickets {
        tasks(team, person, &tickets, &mut out);
    }
    out
}

/// The same addressee resolution as a waiting request, including a taken seat.
/// A seat or external party with several runtime names gives only one scope.
fn requests(team: &Team<'_>, person: &Person, out: &mut Lines) {
    let hosted = &team.hosted;
    if !guest_reads::addresses(team.node, team.body, &hosted.team, &person.id) {
        return;
    }
    out.see.push(team.line(ReadRequests, Addressee, true));
    let mut parties = BTreeSet::new();
    let mut own = false;
    for name in hosted.people.keys().map(|s| Some(s.as_str())).chain([None]) {
        let addressee = hosted.addressee(name);
        if !views::answerers(team.body, hosted, addressee).contains(&&person.id) {
            continue;
        }
        if let Some((id, _)) = views::addressed_party(team.body, hosted, name) {
            parties.insert(id);
        } else {
            own = true;
        }
    }
    if own {
        out.work.extend(answers(team, None));
    }
    for party in parties {
        out.work.extend(answers(team, Some(party)));
    }
}

const CUSTODIES: [Custody; 3] = [Custody::Hardware, Custody::Browser, Custody::File];

/// A choice without text has no custody constraint. Every answer with text
/// goes through the message check in `answer_custody::check`.
fn answers(team: &Team<'_>, party: Option<&Id>) -> Vec<PermissionLine> {
    let (action, rule) = match party {
        Some(_) => (AnswerFor, Relay),
        None => (AnswerRequest, Addressee),
    };
    std::iter::once(None)
        .chain(CUSTODIES.map(Some))
        .map(|custody| {
            let allowed = custody
                .is_none_or(|value| accept::check_custody(&team.hosted, team.body, value).is_ok());
            let mut line = team.line(action, rule, allowed);
            line.scope.party = party.cloned();
            line.scope.custody = custody;
            line
        })
        .collect()
}

fn messages(team: &Team<'_>, person: &Person, view: &TeamView) -> Vec<PermissionLine> {
    let hosted = &team.hosted;
    let offered = view
        .people
        .iter()
        .filter_map(|p| p.talk_target())
        .any(|to| {
            accept::is_offered(view, to)
                && !agent_keys::mapping_of(team.body, hosted, to).is_removed()
        });
    if !offered {
        return vec![];
    }
    let owner = accept::check_owner(hosted, &person.id).is_ok();
    if owner {
        let Ok(kept) = strict_records::conversation_to_keep(team.node, &hosted.org, &hosted.team)
        else {
            return vec![];
        };
        if accept::check_rate(team.node, &kept, &person.id).is_err() {
            return vec![];
        }
    }
    CUSTODIES
        .into_iter()
        .map(|value| {
            let mut line = team.line(
                MessageAgent,
                TeamOwner,
                owner && accept::check_custody(hosted, team.body, value).is_ok(),
            );
            line.scope.custody = Some(value);
            line
        })
        .collect()
}

fn tasks(
    team: &Team<'_>,
    person: &Person,
    tickets: &agency_proto::tickets::Tickets,
    out: &mut Lines,
) {
    let offered = tickets.all();
    let owner = task_changes::check_owner(&team.hosted, &person.id).is_ok();
    if offered.iter().any(|t| t.status_with.is_some()) {
        out.work.push(team.line(SetStatus, TeamOwner, owner));
    }
    if offered.iter().any(|t| t.prioritize_with.is_some()) {
        let allowed = priorities::check_owner(&team.hosted, &person.id).is_ok();
        out.work.push(team.line(Prioritize, TeamOwner, allowed));
    }
    if offered.iter().any(|t| t.assign_with.is_some()) {
        out.work.push(team.line(Assign, TeamOwner, owner));
    }
}
