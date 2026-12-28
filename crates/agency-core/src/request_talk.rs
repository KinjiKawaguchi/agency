//! The requests a person is in talk about (docs/protocol.md, "Requests in talk"): one they have commented on and that
//! nobody has decided since, whichever turn it is on. The list is read from the requests' threads. What the node keeps
//! is how far the person has seen the team's replies (`request-seen.json`), which is their own: nothing of it is sent
//! to another node.
use crate::client::relayed_for;
use crate::error::{Error, Result};
use crate::guests::Caller;
use crate::node::Node;
use crate::views::{mine, runtime_view_with_team_turn, Reader};
use agency_proto::client::TeamSnapshot;
use agency_proto::clock;
use agency_proto::org::OrgDefinition;
use agency_proto::request_talk::{RequestInTalk, SeenInput};
use agency_proto::view::{Request, TeamView};
use agency_proto::{Id, Timestamp};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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

/// Where `member` stands in the talk of `request`, or `None` when they are not in talk about it: their newest message
/// is a comment (words with no option picked, on a request that has options) and no later message picks one.
fn talk_of(request: &Request, member: &Id, seen: Option<&Timestamp>) -> Option<RequestInTalk> {
    if request.options.is_empty() {
        return None;
    }
    let thread = request.thread.as_deref()?;
    let own = thread
        .iter()
        .rposition(|one| one.by.as_ref() == Some(member))?;
    let since = &thread[own..];
    if since.iter().any(|one| one.choice.is_some()) {
        return None;
    }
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

/// A team on this node with the requests of both turns, read for one person: only their `own` are ever answered.
struct WholeView<'a> {
    definition: OrgDefinition,
    member: Id,
    hosted: &'a crate::config::HostedTeam,
    view: TeamView,
}

impl WholeView<'_> {
    fn reader(&self) -> Reader<'_> {
        Reader::Hosted {
            hosted: self.hosted,
            person: &self.member,
            definition: &self.definition,
        }
    }

    /// The requests that are the person's to decide, on either turn.
    fn own(&self) -> Vec<&Request> {
        let ids = mine(&self.view, &self.reader());
        let requests = self.view.requests.iter();
        requests.filter(|one| ids.contains(&one.id)).collect()
    }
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

/// `snapshot`, of a team on this node, with the requests the person is in talk about moved from `mine` to `inTalk` and
/// those on the team's turn added to the view. A request listed in `held` stays there. A team on another node is
/// answered as it is: its node gives no request on its own turn.
pub async fn apart(
    node: &Node,
    caller: &Caller,
    org: &Id,
    team: &Id,
    snapshot: TeamSnapshot,
) -> Result<TeamSnapshot> {
    let Some(hosted) = node.hosted(org, team) else {
        return Ok(snapshot);
    };
    let whole = whole_view(node, caller, org, &hosted).await?;
    let scope = scope(&whole.member, org, team);
    drop_closed(node, &scope, &whole.view)?;
    let seen = node.store().request_seen()?.teams.remove(&scope);
    let in_talk: BTreeMap<String, RequestInTalk> = whole
        .own()
        .into_iter()
        .filter(|one| !snapshot.held.contains_key(&one.id))
        .filter_map(|one| {
            let seen = seen.as_ref().and_then(|of_team| of_team.get(&one.id));
            Some((one.id.clone(), talk_of(one, &whole.member, seen)?))
        })
        .collect();
    Ok(set_apart(snapshot, &whole, in_talk))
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
    let relayed = relayed_for(&whole.definition, whole.hosted, &whole.view, &ids);
    snapshot.view.requests.extend(added);
    snapshot.relayed_for.extend(relayed);
    snapshot.mine.retain(|id| !in_talk.contains_key(id));
    TeamSnapshot {
        in_talk,
        ..snapshot
    }
}

async fn whole_view<'a>(
    node: &Node,
    caller: &Caller,
    org: &Id,
    hosted: &'a crate::config::HostedTeam,
) -> Result<WholeView<'a>> {
    let (doc, person) = crate::client::membership_of(node, caller, org)?;
    let view = runtime_view_with_team_turn(node, hosted).await?;
    Ok(WholeView {
        definition: doc.body,
        member: person.id,
        hosted,
        view,
    })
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
    let hosted = node.hosted(org, team).ok_or_else(not_in_talk)?;
    let whole = whole_view(node, caller, org, &hosted).await?;
    let found = whole.own().into_iter().find(|one| one.id == request);
    let found = found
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
    node.store().save_request_seen(&all)
}

#[cfg(test)]
mod tests;
