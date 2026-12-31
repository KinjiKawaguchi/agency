use super::{Candidate, Notice, NoticeKind};
use crate::holds::Listing;
use crate::node::Node;
use crate::views::{mine, runtime_view, Reader, Replica};
use crate::Result;
use agency_proto::view::Request;
use agency_proto::{Id, OrgDefinition};

#[derive(Default)]
pub(crate) struct WaitingRequests {
    pub(crate) candidates: Vec<Candidate>,
    badge: u32,
}

impl WaitingRequests {
    pub(crate) fn add(&mut self, notice: Candidate, waits_in_inbox: bool) {
        self.candidates.push(notice);
        self.badge = self.badge.saturating_add(u32::from(waits_in_inbox));
    }

    pub(crate) fn badge(&self) -> u32 {
        self.badge
    }

    pub(crate) fn extend(&mut self, other: Self) {
        self.badge = self.badge.saturating_add(other.badge);
        self.candidates.extend(other.candidates);
    }
}

/// The team's label as the org's signed definition gives it (`TeamPlace.label`: 1 to 80 characters, no control
/// character), or `<org>/<team>` when it names no such team. Never the label of a runtime's view, which for a team on
/// another node is that node's word, only length-checked, and a notice reaches a lock screen.
fn team_label(definition: &OrgDefinition, team: &Id) -> String {
    definition
        .team(team)
        .map_or_else(|| format!("{}/{team}", definition.org), |place| place.label)
}

fn waiting(org: &Id, team: &Id, label: &str, request: &Request, is_hidden: bool) -> Candidate {
    let shown = |text: &str| (!is_hidden).then(|| text.to_owned());
    Candidate {
        key: format!("{org}/{team}/{}", request.id),
        notice: Notice {
            kind: NoticeKind::Request {
                org: org.clone(),
                team: team.clone(),
                request: request.id.clone(),
                team_label: shown(label),
                title: shown(&request.title),
            },
            badge: 0,
        },
    }
}

/// Requests that are the owner's to decide in one team, by the same rule as `TeamSnapshot.mine`.
async fn waiting_in(
    node: &Node,
    definition: &OrgDefinition,
    team: &Id,
    is_hidden: bool,
) -> Result<WaitingRequests> {
    let org = &definition.org;
    let Some(person) = definition.member(&node.account()) else {
        return Ok(WaitingRequests::default());
    };
    if let Some(hosted) = node.hosted(org, team) {
        return Ok(waiting_in_hosted(node, definition, &hosted, &person.id, is_hidden).await);
    }
    let (view, mine) = {
        let replica = node.store().load_replica(org, team)?.unwrap_or_default();
        let Replica {
            view,
            viewer,
            answers_for,
            is_not_found,
            ..
        } = replica;
        let Some(view) = view else {
            return Ok(WaitingRequests::default());
        };
        let reader = Reader::remote(viewer.as_deref(), &answers_for, is_not_found);
        let mine = mine(&view, &reader);
        (view, mine)
    };
    let label = team_label(definition, team);
    let requests = view.requests.iter();
    let waiting = requests
        .filter(|request| mine.contains(&request.id))
        .map(|request| waiting(org, team, &label, request, is_hidden))
        .collect();
    let listing = Listing::Elsewhere(&view.requests);
    Ok(crate::holds::on_push(
        node,
        &person.id,
        org,
        team,
        listing,
        &view.requests,
        waiting,
    )
    .await)
}

/// Requests that are `person`'s to decide in a team on this node, by the same rule as `TeamSnapshot.mine`.
pub(crate) async fn waiting_in_hosted(
    node: &Node,
    definition: &OrgDefinition,
    hosted: &crate::config::HostedTeam,
    person: &Id,
    is_hidden: bool,
) -> WaitingRequests {
    let Ok(view) = runtime_view(node, hosted).await else {
        return WaitingRequests::default();
    };
    let reader = Reader::Hosted {
        hosted,
        person,
        definition,
    };
    let mine = mine(&view, &reader);
    let label = team_label(definition, &hosted.team);
    let (org, team) = (&definition.org, &hosted.team);
    let waiting = view
        .requests
        .iter()
        .filter(|request| mine.contains(&request.id))
        .map(|request| waiting(org, team, &label, request, is_hidden))
        .collect();
    let listing = Listing::Here(hosted);
    crate::holds::on_push(node, person, org, team, listing, &view.requests, waiting).await
}

pub(super) async fn waiting_for_owner(node: &Node, is_hidden: bool) -> Result<WaitingRequests> {
    let mut all = WaitingRequests::default();
    for doc in node.store().read_orgs()? {
        for place in doc.body.teams() {
            all.extend(waiting_in(node, &doc.body, &place.id, is_hidden).await?);
        }
    }
    Ok(all)
}
