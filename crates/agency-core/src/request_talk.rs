//! The requests a person is in talk about (docs/protocol.md, "Requests in talk"): one they have commented on and that
//! nobody has decided since, whichever turn it is on. The list is read from the requests' threads. What the node keeps
//! is how far the person has seen the team's replies (`request-seen.json`), which is their own: nothing of it is sent
//! to another node. Of a team on another node, the requests on the team's turn are asked of that node (`refreshed`),
//! which answers them to the reader they are (`hosted_talk`).
use crate::client::{relayed_for, remote_relayed_for};
use crate::config::HostedTeam;
use crate::error::{Error, Result};
use crate::guests::Caller;
use crate::node::Node;
use crate::views::{mine, runtime_view_with_team_turn, Reader};
use agency_proto::client::TeamSnapshot;
use agency_proto::clock;
use agency_proto::org::OrgDefinition;
use agency_proto::request_talk::{RequestInTalk, SeenInput};
use agency_proto::view::{AnswersFor, Request, TeamView, ThreadMessage};
use agency_proto::{Id, Timestamp};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

mod elsewhere;
mod served;
pub(crate) use elsewhere::refreshed;
pub use served::hosted_talk;

/// The most records of one team that are kept for one person.
pub const MAX_SEEN: usize = 200;

/// `request-seen.json`: for each person and team (`<member>/<org>/<team>`), how far they have seen the thread of each
/// request, by id.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestsSeen {
    #[serde(default)]
    pub teams: BTreeMap<String, BTreeMap<String, Timestamp>>,
}

fn is_after(one: &Timestamp, other: &Timestamp) -> bool {
    matches!(
        (clock::parse(one.as_str()), clock::parse(other.as_str())),
        (Some(one), Some(other)) if one > other
    )
}

/// The member last wrote without choosing an option and no one chose one after them.
/// The proposal may since have lost all its options.
pub(crate) fn since_message<'a>(request: &'a Request, member: &Id) -> Option<&'a [ThreadMessage]> {
    let thread = request.thread.as_deref()?;
    let own = thread
        .iter()
        .rposition(|one| one.by.as_ref() == Some(member))?;
    let since = &thread[own..];
    since
        .iter()
        .all(|one| one.choice.is_none())
        .then_some(since)
}

/// A request with options is in talk from the member's last comment until somebody chooses.
fn talk_of(request: &Request, member: &Id, seen: Option<&Timestamp>) -> Option<RequestInTalk> {
    if request.options.is_empty() {
        return None;
    }
    let since = since_message(request, member)?;
    let replied_at = since
        .iter()
        .rev()
        .find(|one| one.by.is_none())
        .map(|one| one.at.clone());
    let is_unread = replied_at
        .as_ref()
        .is_some_and(|at| seen.is_none_or(|seen| is_after(at, seen)));
    Some(RequestInTalk {
        replied_at,
        is_unread,
    })
}

pub(crate) fn in_talk(request: &Request, member: &Id) -> bool {
    talk_of(request, member, None).is_some()
}

/// A team with the requests of both turns, read for one person: only their `own` are ever answered.
struct WholeView {
    definition: OrgDefinition,
    member: Id,
    view: TeamView,
    /// The ids of the requests that are the person's to decide, on either turn.
    own: Vec<String>,
    source: Source,
}

/// Where the team runs, with what its labels of the parties a request is addressed to are read from.
enum Source {
    Here(Box<HostedTeam>),
    /// Another node, with the seats and parties it says the person answers for.
    Elsewhere(Vec<AnswersFor>),
}

impl WholeView {
    fn here(definition: OrgDefinition, hosted: HostedTeam, member: Id, view: TeamView) -> Self {
        let reader = Reader::Hosted {
            hosted: &hosted,
            person: &member,
            definition: &definition,
        };
        let own = mine(&view, &reader);
        WholeView {
            definition,
            member,
            view,
            own,
            source: Source::Here(Box::new(hosted)),
        }
    }

    fn own(&self) -> impl Iterator<Item = &Request> {
        let requests = self.view.requests.iter();
        requests.filter(|one| self.own.contains(&one.id))
    }

    fn relayed_for(&self, ids: &[String]) -> BTreeMap<String, String> {
        match &self.source {
            Source::Here(hosted) => relayed_for(&self.definition, hosted, &self.view, ids),
            Source::Elsewhere(answers_for) => {
                remote_relayed_for(&self.definition, answers_for, &self.member, &self.view, ids)
            }
        }
    }
}

/// `view` with those of `talk` that it does not list.
fn with_talk(mut view: TeamView, talk: &[Request]) -> TeamView {
    let is_listed = |one: &Request| view.requests.iter().any(|other| other.id == one.id);
    let added: Vec<Request> = talk.iter().filter(|one| !is_listed(one)).cloned().collect();
    view.requests.extend(added);
    view
}

fn scope(member: &Id, org: &Id, team: &Id) -> String {
    format!("{member}/{org}/{team}")
}

/// Drops what `scope` has seen of requests that `view` no longer lists: they are closed.
fn drop_closed(node: &Node, scope: &str, view: &TeamView) -> Result<()> {
    let _order = node.hold_order();
    let mut all = node.store().request_seen()?;
    let Some(of_team) = all.teams.get_mut(scope) else {
        return Ok(());
    };
    let before = of_team.len();
    of_team.retain(|request, _| view.requests.iter().any(|one| &one.id == request));
    if of_team.len() == before {
        return Ok(());
    }
    if of_team.is_empty() {
        all.teams.remove(scope);
    }
    node.store().save_request_seen(&all)
}

/// Forgets what was seen by every member, org and team `is_gone` names. The caller has the order of holds.
pub(crate) fn forget(node: &Node, is_gone: &impl Fn(&str, &str, &str) -> bool) -> Result<()> {
    let mut all = node.store().request_seen()?;
    let before = all.teams.len();
    all.teams.retain(|scope, _| {
        let parts: Vec<&str> = scope.split('/').collect();
        !matches!(parts[..], [member, org, team] if is_gone(member, org, team))
    });
    if all.teams.len() == before {
        return Ok(());
    }
    node.store().save_request_seen(&all)
}

/// `snapshot` with the requests the person is in talk about moved from `mine` to `inTalk` and those on the team's turn
/// added to the view. With `is_holds_apart` a request the person holds is not among them, whichever turn it is on.
pub async fn apart(
    node: &Node,
    caller: &Caller,
    org: &Id,
    team: &Id,
    snapshot: TeamSnapshot,
    is_holds_apart: bool,
) -> Result<TeamSnapshot> {
    let Some(whole) = whole_view(node, caller, org, team).await? else {
        return Ok(snapshot);
    };
    let scope = scope(&whole.member, org, team);
    // Of a team elsewhere the records are dropped where it is read (`refreshed`), which knows what the read had.
    if matches!(whole.source, Source::Here(_)) {
        drop_closed(node, &scope, &whole.view)?;
    }
    let seen = node.store().request_seen()?.teams.remove(&scope);
    let held = match is_holds_apart {
        true => crate::holds::holding(node, &whole.member, org, team)?,
        false => BTreeSet::new(),
    };
    let snapshot = with_changes(node, &whole.member, org, team, snapshot);
    let in_talk: BTreeMap<String, RequestInTalk> = whole
        .own()
        .filter(|one| !held.contains(&one.id) && !snapshot.changed.contains(&one.id))
        .filter_map(|one| {
            let seen = seen.as_ref().and_then(|of_team| of_team.get(&one.id));
            Some((one.id.clone(), talk_of(one, &whole.member, seen)?))
        })
        .collect();
    Ok(set_apart(snapshot, &whole, in_talk))
}

fn with_changes(
    node: &Node,
    member: &Id,
    org: &Id,
    team: &Id,
    mut snapshot: TeamSnapshot,
) -> TeamSnapshot {
    let comments =
        crate::holds::changed::comments(node, member, org, team, &snapshot.view.requests);
    for request in &snapshot.view.requests {
        if snapshot.mine.contains(&request.id)
            && !snapshot.changed.contains(&request.id)
            && crate::holds::changed::since_comment(&comments, request)
        {
            snapshot.changed.push(request.id.clone());
        }
    }
    snapshot
}

fn set_apart(
    mut snapshot: TeamSnapshot,
    whole: &WholeView,
    in_talk: BTreeMap<String, RequestInTalk>,
) -> TeamSnapshot {
    let ids: Vec<String> = in_talk.keys().cloned().collect();
    let listed = &snapshot.view.requests;
    let added: Vec<Request> = whole
        .view
        .requests
        .iter()
        .filter(|one| ids.contains(&one.id) && !listed.iter().any(|other| other.id == one.id))
        .cloned()
        .collect();
    let relayed = whole.relayed_for(&ids);
    snapshot.view.requests.extend(added);
    snapshot.relayed_for.extend(relayed);
    snapshot.mine.retain(|id| !in_talk.contains_key(id));
    TeamSnapshot {
        in_talk,
        ..snapshot
    }
}

/// The team read for the caller, or `None` while there is no replica of a team on another node to read the talk from.
/// Only this node's own account reads such a team: the read of it refuses a guest before this.
async fn whole_view(
    node: &Node,
    caller: &Caller,
    org: &Id,
    team: &Id,
) -> Result<Option<WholeView>> {
    let (doc, person) = crate::client::membership_of(node, caller, org)?;
    if let Some(hosted) = node.hosted(org, team) {
        let view = runtime_view_with_team_turn(node, &hosted).await?;
        return Ok(Some(WholeView::here(doc.body, hosted, person.id, view)));
    }
    let replica = node.store().load_replica(org, team)?.unwrap_or_default();
    let Some(view) = &replica.view else {
        return Ok(None);
    };
    let view = with_talk(view.clone(), &replica.talk);
    let own = mine(&view, &Reader::of_replica(&replica));
    Ok(Some(WholeView {
        definition: doc.body,
        member: person.id,
        view,
        own,
        source: Source::Elsewhere(replica.answers_for),
    }))
}

/// Records that the caller has seen the thread of `request` up to `input.up_to`, or to its newest message when that is
/// earlier. It never moves back. Every request that is not in talk for the caller is refused alike, whether or not there
/// is one of that id.
pub async fn mark_seen(
    node: &Node,
    caller: &Caller,
    org: &Id,
    team: &Id,
    request: &str,
    input: SeenInput,
) -> Result<()> {
    let not_in_talk = || Error::not_found("no such request is in talk");
    // Refused here as a read of the team would refuse the caller.
    crate::holds::snapshot_of(node, caller, org, team).await?;
    let whole = whole_view(node, caller, org, team).await?;
    let whole = whole.ok_or_else(not_in_talk)?;
    let found = whole
        .own()
        .find(|one| one.id == request)
        .filter(|one| talk_of(one, &whole.member, None).is_some())
        .ok_or_else(not_in_talk)?;
    let newest = found.thread.as_deref().and_then(|thread| thread.last());
    let newest = &newest.ok_or_else(not_in_talk)?.at;
    let scope = scope(&whole.member, org, team);
    keep(node, &scope, request, input.up_to, newest)
}

/// What is kept after a mark of `up_to` on a thread whose newest message is of `newest`: no later than `newest`, and
/// later than what was `kept`. `None` when what was kept stays.
fn advanced(kept: Option<&Timestamp>, up_to: Timestamp, newest: &Timestamp) -> Option<Timestamp> {
    let up_to = match is_after(&up_to, newest) {
        true => newest.clone(),
        false => up_to,
    };
    let is_further = kept.is_none_or(|kept| is_after(&up_to, kept));
    is_further.then_some(up_to)
}

fn keep(
    node: &Node,
    scope: &str,
    request: &str,
    up_to: Timestamp,
    newest: &Timestamp,
) -> Result<()> {
    let _order = node.hold_order();
    let mut all = node.store().request_seen()?;
    let of_team = all.teams.entry(scope.to_owned()).or_default();
    let Some(next) = advanced(of_team.get(request), up_to, newest) else {
        return Ok(());
    };
    of_team.insert(request.to_owned(), next);
    within_bound(of_team);
    node.store().save_request_seen(&all)
}

/// Drops the records with the oldest marks while there are more than `MAX_SEEN`: a team's node that never lets this
/// one see that a request closed does not make it keep more.
fn within_bound(of_team: &mut BTreeMap<String, Timestamp>) {
    while of_team.len() > MAX_SEEN {
        let oldest = of_team
            .iter()
            .min_by_key(|(_, up_to)| clock::parse(up_to.as_str()))
            .map(|(request, _)| request.clone());
        let Some(oldest) = oldest else {
            return;
        };
        of_team.remove(&oldest);
    }
}

#[cfg(test)]
mod tests;
