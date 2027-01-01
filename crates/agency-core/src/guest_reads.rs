//! What a guest reads through the Client API, scoped to its hosted member (docs/protocol.md, "Guests"): its
//! own org and the teams on this node that address it, only the requests it answers, its own devices, and
//! none of the owner's: no funding, home nodes, held root changes, recovery, or other orgs.
use crate::client::{membership_of, relayed_for, team_ref};
use crate::device_clients::KnownClients;
use crate::devices::my_devices;
use crate::error::{Error, Result};
use crate::guests::{Caller, Guest};
use crate::node::Node;
use crate::push::is_hiding_titles;
use crate::views::{
    answerer_view, answerers, mine, runtime_view, viewer_name, waiting_on_viewer, Reader,
};
use agency_proto::client::{
    AccountRef, DeviceList, GuestRef, Me, OrgDevices, OrgRef, SnapshotSource, TeamSnapshot,
};
use agency_proto::page::LibraryUrl;
use agency_proto::view::TeamView;
use agency_proto::Id;

/// Whether the team `place` runs on this node and addresses `member`: by a runtime name, or through a seat
/// or external party it answers for.
pub(crate) fn addresses(
    node: &Node,
    definition: &agency_proto::OrgDefinition,
    team: &Id,
    member: &Id,
) -> bool {
    let Some(hosted) = node.hosted(&definition.org, team) else {
        return false;
    };
    viewer_name(&hosted, member).is_some()
        || hosted
            .people
            .values()
            .any(|id| id != member && answerers(definition, &hosted, id).contains(&member))
}

fn supports_request_groups(about: &agency_proto::about::About) -> bool {
    use agency_proto::about::Capability;
    about.lists(Capability::RequestHolds) && about.lists(Capability::RequestTalk)
}

/// The guest's `/api/me`: its member, its org, and the teams here that address it.
pub fn me(node: &Node, guest: &Guest) -> Result<Me> {
    let caller = Caller::Guest(guest.clone());
    let (doc, person) = membership_of(node, &caller, &guest.org)?;
    let teams = doc
        .body
        .teams()
        .filter(|place| addresses(node, &doc.body, &place.id, &guest.member))
        .map(|place| team_ref(node, &doc.body.org, &place, &person))
        .collect::<Result<Vec<_>>>()?;
    Ok(Me {
        account: AccountRef {
            id: person.id.clone(),
            label: person.label.clone(),
            // A hosted member has no account key.
            fingerprint: String::new(),
        },
        orgs: vec![OrgRef {
            id: doc.body.org.clone(),
            label: doc.body.label.clone(),
            is_root: false,
            teams,
            recovery: None,
            recovery_key: None,
        }],
        funding: vec![],
        hides_titles: is_hiding_titles(node),
        node_id: agency_proto::client::node_id(&node.config().url),
        home_nodes: None,
        root_changes: None,
        root_approvals: None,
        team_node_notices: None,
        supports_request_groups: supports_request_groups(&crate::about::this_node()),
        guest: Some(GuestRef {
            member: guest.member.clone(),
            org: guest.org.clone(),
        }),
    })
}

/// A team as the guest reads it: only a team on this node that addresses it, and in it only the requests it
/// answers, with no people, work, or epics (the answerer's view).
pub async fn team_snapshot(
    node: &Node,
    guest: &Guest,
    org: &Id,
    team: &Id,
) -> Result<TeamSnapshot> {
    let caller = Caller::Guest(guest.clone());
    let (doc, person) = membership_of(node, &caller, org)?;
    let not_found = || Error::not_found("not found");
    if !addresses(node, &doc.body, team, &person.id) {
        return Err(not_found());
    }
    let hosted = node.hosted(org, team).ok_or_else(not_found)?;
    let view = answerer_view(
        runtime_view(node, &hosted).await?,
        &hosted,
        &person.id,
        &doc.body,
    );
    let reader = Reader::Hosted {
        hosted: &hosted,
        person: &person.id,
        definition: &doc.body,
    };
    let viewer = viewer_name(&hosted, &person.id);
    let mine = mine(&view, &reader);
    Ok(TeamSnapshot {
        relayed_for: relayed_for(&doc.body, &hosted, &view, &mine),
        mine,
        waiting_on_viewer: waiting_on_viewer(&view, viewer.as_deref()),
        // A guest's view is cut to what it answers (`answerer_view`): which participants are the org's agents is not
        // part of it.
        agent_parties: vec![],
        person_parties: vec![],
        // The node's rule requests are addressed to the owner, so none is in a guest's view.
        rule_requests: vec![],
        held: Default::default(),
        changed: Vec::new(),
        in_talk: Default::default(),
        view,
        viewer,
        source: SnapshotSource::Local,
    })
}

/// Whether a page in a request the guest answers names `library`. A guest has the node fetch a library only for a page it
/// is given: the node holds nothing for it that no page of its own view names, so that what one guest reads cannot take
/// the room the pages of the others need.
pub async fn names_library(node: &Node, guest: &Guest, library: &LibraryUrl) -> bool {
    let caller = Caller::Guest(guest.clone());
    let Ok((doc, _)) = membership_of(node, &caller, &guest.org) else {
        return false;
    };
    for place in doc.body.teams() {
        // A team that does not address the guest is refused here, and its pages are not the guest's.
        let Ok(snapshot) = team_snapshot(node, guest, &guest.org, &place.id).await else {
            continue;
        };
        if view_names_library(&snapshot.view, library) {
            return true;
        }
    }
    false
}

/// Whether a page of a request in `view` names `library`.
fn view_names_library(view: &TeamView, library: &LibraryUrl) -> bool {
    view.requests
        .iter()
        .filter_map(|request| request.explanation.as_ref()?.page.as_ref())
        .any(|page| library.is_named_in(&page.html))
}

/// The guest's own devices in its org and the devices that ask to be added for its member, and no command:
/// that is the owner's.
pub fn device_list(node: &Node, guest: &Guest) -> Result<DeviceList> {
    let caller = Caller::Guest(guest.clone());
    let (doc, _) = membership_of(node, &caller, &guest.org)?;
    let devices = my_devices(&doc.body, &guest.member);
    Ok(DeviceList {
        clients: KnownClients::read(node).of_all(devices),
        orgs: vec![OrgDevices {
            devices: devices.to_vec(),
            org: doc.body.org,
        }],
        requests: crate::devices::guest_requests(
            node,
            &GuestRef {
                member: guest.member.clone(),
                org: guest.org.clone(),
            },
        )?,
        node: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_proto::explanation::{Background, Explanation};
    use agency_proto::page::Page;
    use agency_proto::view::{AnswerWith, Request, RequestKind};
    use agency_proto::Timestamp;

    const REACT: &str = "https://cdn.jsdelivr.net/npm/react@18.3.1/umd/react.production.min.js";
    const OTHER: &str = "https://unpkg.com/lodash@4.17.21/lodash.min.js";

    fn request(page: Option<&str>) -> Request {
        Request {
            id: "r-1".into(),
            kind: RequestKind::Question,
            title: "Which one?".into(),
            context: String::new(),
            document: None,
            from: "lead".into(),
            to: None,
            created_at: Timestamp::parse("2026-11-24T12:00:00Z").unwrap(),
            issue: None,
            blocks: vec![],
            options: vec![],
            thread: None,
            explanation: Some(Explanation {
                summary: String::new(),
                background: Background {
                    about: String::new(),
                    why_now: String::new(),
                    if_nobody_decides: String::new(),
                    terms: None,
                },
                parts: vec![],
                page: page.map(|html| Page {
                    html: html.to_owned(),
                    fallback: "In words.".into(),
                }),
            }),
            answer_with: AnswerWith {
                kind: agency_proto::EnvelopeKind::Answer,
                target: "r-1".into(),
            },
            waiting: None,
            via: None,
        }
    }

    fn view(requests: Vec<Request>) -> TeamView {
        TeamView {
            org: Id::parse("acme").unwrap(),
            team: Id::parse("app").unwrap(),
            label: "App".into(),
            generated_at: Timestamp::parse("2026-11-24T12:00:00Z").unwrap(),
            people: vec![],
            requests,
            work: vec![],
            epics: vec![],
            needs_members: None,
        }
    }

    #[test]
    fn a_view_names_the_libraries_of_the_pages_of_its_requests_and_no_other() {
        let page = format!("<script src=\"{REACT}\"></script>");
        let named = view(vec![request(None), request(Some(&page))]);
        let react = LibraryUrl::parse(REACT).unwrap();
        let other = LibraryUrl::parse(OTHER).unwrap();
        assert!(view_names_library(&named, &react));
        assert!(!view_names_library(&named, &other));
        assert!(!view_names_library(&view(vec![request(None)]), &react));
        assert!(!view_names_library(&view(vec![]), &react));
    }
}

#[cfg(test)]
mod request_groups {
    use super::supports_request_groups;
    use agency_proto::about::Capability;

    #[test]
    fn a_guest_needs_both_capabilities_to_read_the_groups() {
        let about = crate::about::this_node();
        assert!(supports_request_groups(&about));
        for missing in [Capability::RequestHolds, Capability::RequestTalk] {
            let mut one = about.clone();
            one.capabilities.retain(|name| name != missing.name());
            assert!(!supports_request_groups(&one));
        }
    }
}
