//! The proposal the member saw differs from what the team now asks. A reply, the turn and the
//! number of people waiting are not changes to the proposal.
use super::{is_holding, scope, KeptHold};
use crate::node::Node;
use crate::views::{is_addressed_to, Reader};
use agency_proto::digest::sha256_hex;
use agency_proto::view::Request;
use agency_proto::{clock, Id, Timestamp};
use std::collections::BTreeMap;

pub(super) fn proposal(request: &Request) -> String {
    let body = (
        request.kind,
        &request.from,
        &request.created_at,
        &request.title,
        &request.context,
        &request.document,
        &request.explanation,
        &request.options,
    );
    sha256_hex(&serde_json::to_vec(&body).expect("a request is JSON"))
}

impl KeptHold {
    pub(super) fn changed(&self, request: &Request) -> bool {
        self.proposal
            .as_ref()
            .is_some_and(|was| *was != proposal(request))
    }
}

/// What the most recent comment answered, from the same decision record as the person's history.
/// No second copy of request text is kept. A missing record cannot establish a change.
pub(crate) fn comments(
    node: &Node,
    member: &Id,
    org: &Id,
    team: &Id,
    requests: &[Request],
) -> BTreeMap<String, String> {
    let mut prior = BTreeMap::new();
    if !requests
        .iter()
        .any(|one| crate::request_talk::since_message(one, member).is_some())
    {
        return prior;
    }
    let Ok(doc) = crate::orgs::load(node, org) else {
        return prior;
    };
    let Some(person) = doc.body.people.iter().find(|one| one.id == *member) else {
        return prior;
    };
    let Ok(log) = node.store().recent_decisions(usize::MAX) else {
        return prior;
    };
    for record in log {
        if record.org != *org
            || record.team != *team
            || !record.is_by(&person.account, &node.account())
            || record.payload.choice.is_some()
        {
            continue;
        }
        let Some(was) = record.request else { continue };
        if was.options.is_empty() {
            continue;
        }
        let current = requests
            .iter()
            .find(|one| one.id == was.id && one.created_at == was.created_at);
        if current.is_some_and(|one| crate::request_talk::since_message(one, member).is_some()) {
            prior
                .entry(was.id.clone())
                .or_insert_with(|| proposal(&was));
        }
    }
    prior
}

pub(crate) fn since_comment(prior: &BTreeMap<String, String>, request: &Request) -> bool {
    prior
        .get(&request.id)
        .is_some_and(|was| *was != proposal(request))
}

fn earliest(other: &mut Option<Timestamp>, until: &Option<Timestamp>) {
    let Some(at) = until else { return };
    if other
        .as_ref()
        .is_none_or(|old| clock::parse(old.as_str()) > clock::parse(at.as_str()))
    {
        *other = until.clone();
    }
}

/// The author's tools can read only an end time (or no time) for one of the author's own requests.
/// A shared addressee gives one entry, the earliest time to reconsider it. Never send a member,
/// a setting time, a client or anything of a request that is no longer addressed to that member.
pub(crate) fn for_author(
    node: &Node,
    hosted: &crate::config::HostedTeam,
    requests: &[Request],
) -> BTreeMap<String, Option<Timestamp>> {
    let mut times = BTreeMap::new();
    let (org, team) = (&hosted.org, &hosted.team);
    let Ok(all) = node.store().request_holds() else {
        return times;
    };
    if all.teams.is_empty() {
        return times;
    }
    let Ok(doc) = crate::orgs::load(node, org) else {
        return times;
    };
    for member in &doc.body.people {
        let Some(holds) = all.teams.get(&scope(&member.id, org, team)) else {
            continue;
        };
        let reader = Reader::Hosted {
            hosted,
            person: &member.id,
            definition: &doc.body,
        };
        for request in requests {
            let Some(kept) = holds.get(&request.id) else {
                continue;
            };
            if !is_holding(&kept.hold, node.now())
                || kept.changed(request)
                || !is_addressed_to(&reader, request)
                || kept.proposal.is_none()
            {
                continue;
            }
            let until = &kept.hold.until;
            times
                .entry(request.id.clone())
                .and_modify(|other| earliest(other, until))
                .or_insert_with(|| until.clone());
        }
    }
    times
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_known_time_wins_including_fractional_seconds() {
        let earlier = Some(Timestamp::parse("2026-01-01T00:00:00Z").unwrap());
        let later = Some(Timestamp::parse("2026-01-01T00:00:00.1Z").unwrap());
        let mut first = None;
        earliest(&mut first, &later);
        assert_eq!(first, later);
        earliest(&mut first, &earlier);
        earliest(&mut first, &None);
        earliest(&mut first, &later);
        assert_eq!(first, earlier);
    }
}
