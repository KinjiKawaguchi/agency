//! Requests a person has put off (docs/protocol.md, "Holding a request"). A hold is the reader's own view of a
//! request: their home node keeps it (`request-holds.json`) and lists the request apart. Nothing of it is signed or
//! sent to another node, and whoever else may answer the request sees it as before.
use crate::config::HostedTeam;
use crate::error::{Error, ErrorKind, Result};
use crate::guests::Caller;
use crate::node::Node;
use crate::push::Candidate;
use agency_proto::client::TeamSnapshot;
use agency_proto::clock::{self, Duration, OffsetDateTime};
use agency_proto::holds::{HoldInput, RequestHold};
use agency_proto::view::{AnswerWith, Request};
use agency_proto::{EnvelopeKind, Id, Timestamp};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) mod changed;

/// The longest a hold with a time lasts.
pub const MAX_HOLD_DAYS: i64 = 366;
/// The most holds one person has in one team at once.
pub const MAX_HOLDS: usize = 200;
/// How old a hold is before the request's absence from the team's list drops it: longer than any read the node
/// keeps of a view, so that a view from before the request was filed drops nothing.
const DROPPED_AFTER_MINUTES: i64 = 10;
/// How long a hold outlasts its start, and its time, while another node's view does not list its request. That view
/// has the owner's turn alone, so a request on the team's turn is not to be told from one that is gone.
const UNLISTED_ELSEWHERE_DAYS: i64 = 30;

/// Where the requests that are still there are read, to drop the holds of the rest.
pub(crate) enum Listing<'a> {
    /// A team on this node, whose runtime is asked for both turns.
    Here(&'a HostedTeam),
    /// A team on another node, whose view has the owner's turn alone.
    Elsewhere(&'a [Request]),
}

/// A hold as the node keeps it, with the envelope that would answer the request: one the node takes from the person
/// ends the hold.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeptHold {
    #[serde(flatten)]
    pub hold: RequestHold,
    pub answer_with: AnswerWith,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposal: Option<String>,
}

/// `request-holds.json`: for each person and team (`<member>/<org>/<team>`), the held requests by id.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestHolds {
    #[serde(default)]
    pub teams: BTreeMap<String, BTreeMap<String, KeptHold>>,
}

/// The one order in which holds are written and answers end them, guarded by the node (`Node::hold_order`). An answer
/// taken while a hold is being set is kept here until none is, so that a hold of a view read before the answer is not
/// written after it.
#[derive(Default)]
pub(crate) struct HoldOrder {
    being_set: usize,
    answered: Vec<(String, EnvelopeKind, String)>,
}

impl HoldOrder {
    /// A hold begins to be set. Gives the place in the answers from which one counts against it.
    fn start(&mut self) -> usize {
        self.being_set += 1;
        self.answered.len()
    }

    fn finish(&mut self) {
        self.being_set -= 1;
        if self.being_set == 0 {
            self.answered.clear();
        }
    }

    fn note(&mut self, scope: &str, kind: EnvelopeKind, target: &str) {
        if self.being_set > 0 {
            let answer = (scope.to_owned(), kind, target.to_owned());
            self.answered.push(answer);
        }
    }

    fn is_answered_since(&self, since: usize, scope: &str, kept: &KeptHold) -> bool {
        self.answered[since..]
            .iter()
            .any(|(of, kind, target)| of == scope && is_answer(kept, *kind, target))
    }
}

/// A hold being set, from before its view is read until it is written or refused.
struct Setting<'a> {
    node: &'a Node,
    since: usize,
}

impl<'a> Setting<'a> {
    fn start(node: &'a Node) -> Self {
        let since = node.hold_order().start();
        Setting { node, since }
    }
}

impl Drop for Setting<'_> {
    fn drop(&mut self) {
        self.node.hold_order().finish();
    }
}

fn scope(member: &Id, org: &Id, team: &Id) -> String {
    format!("{member}/{org}/{team}")
}

/// Whether the hold still keeps its request away at `now`.
pub fn is_holding(hold: &RequestHold, now: OffsetDateTime) -> bool {
    hold.until
        .as_ref()
        .is_none_or(|until| clock::parse(until.as_str()).is_some_and(|until| now < until))
}

fn check_until(until: &Timestamp, now: OffsetDateTime) -> Result<()> {
    let is_within = clock::parse(until.as_str())
        .is_some_and(|until| until > now && until - now <= Duration::days(MAX_HOLD_DAYS));
    if !is_within {
        return Err(Error::bad_request(format!(
            "until is a time to come, at most {MAX_HOLD_DAYS} days ahead"
        )));
    }
    Ok(())
}

pub(crate) async fn snapshot_of(
    node: &Node,
    caller: &Caller,
    org: &Id,
    team: &Id,
) -> Result<TeamSnapshot> {
    match caller {
        Caller::Owner => crate::client::team_snapshot(node, org, team).await,
        Caller::Guest(guest) => crate::guest_reads::team_snapshot(node, guest, org, team).await,
    }
}

fn member_of(node: &Node, caller: &Caller, org: &Id) -> Result<Id> {
    let (_, person) = crate::client::membership_of(node, caller, org)?;
    Ok(person.id)
}

/// Puts off `request`, which must be one that waits for the caller, until `input.until` or without a time. A hold
/// the caller already has on it is replaced. Refused when the caller answers it while this is under way.
pub async fn hold(
    node: &Node,
    caller: &Caller,
    org: &Id,
    team: &Id,
    request: &str,
    input: HoldInput,
    claimed_client: Option<String>,
) -> Result<RequestHold> {
    let member = member_of(node, caller, org)?;
    if let Some(until) = &input.until {
        check_until(until, node.now())?;
    }
    let setting = Setting::start(node);
    let snapshot = snapshot_of(node, caller, org, team).await?;
    let is_waiting = snapshot.mine.iter().any(|one| one == request);
    let scope = scope(&member, org, team);
    let hosted = node.hosted(org, team);
    let listed = Listing::Elsewhere(&snapshot.view.requests);
    let listing = hosted.as_ref().map_or(listed, Listing::Here);
    drop_gone(node, &scope, listing).await?;
    let found = snapshot
        .view
        .requests
        .iter()
        .find(|one| is_waiting && one.id == request)
        .ok_or_else(|| Error::not_found("no such request waits for you"))?;
    let hold = RequestHold {
        at: Timestamp::parse(&node.now_text()).map_err(|error| Error::internal(error.0))?,
        until: input.until,
        claimed_client,
    };
    let kept = KeptHold {
        hold: hold.clone(),
        answer_with: found.answer_with.clone(),
        proposal: Some(changed::proposal(found)),
    };
    keep(&setting, &scope, request, kept)?;
    Ok(hold)
}

fn keep(setting: &Setting, scope: &str, request: &str, kept: KeptHold) -> Result<()> {
    let node = setting.node;
    let order = node.hold_order();
    if order.is_answered_since(setting.since, scope, &kept) {
        return Err(Error::new(
            ErrorKind::Conflict,
            "the request was answered while it was being put off; read the team again",
        ));
    }
    let mut all = node.store().request_holds()?;
    let of_team = all.teams.entry(scope.to_owned()).or_default();
    let now = node.now();
    let holds_now = |one: &KeptHold| is_holding(&one.hold, now);
    let holding = of_team.values().filter(|one| holds_now(one)).count();
    if holding >= MAX_HOLDS && !of_team.get(request).is_some_and(holds_now) {
        return Err(Error::new(
            ErrorKind::Conflict,
            format!("at most {MAX_HOLDS} requests of a team are held at once"),
        ));
    }
    of_team.insert(request.to_owned(), kept);
    node.store().save_request_holds(&all)
}

/// Drops the holds of `scope` that `is_gone` names. The caller has the order of holds.
fn drop_in_order(
    node: &Node,
    scope: &str,
    is_gone: impl Fn(&str, &KeptHold) -> bool,
) -> Result<()> {
    let mut all = node.store().request_holds()?;
    let Some(of_team) = all.teams.get_mut(scope) else {
        return Ok(());
    };
    let before = of_team.len();
    of_team.retain(|request, kept| !is_gone(request, kept));
    if of_team.len() == before {
        return Ok(());
    }
    if of_team.is_empty() {
        all.teams.remove(scope);
    }
    node.store().save_request_holds(&all)
}

fn drop_where(node: &Node, scope: &str, is_gone: impl Fn(&str, &KeptHold) -> bool) -> Result<()> {
    let _order = node.hold_order();
    drop_in_order(node, scope, is_gone)
}

/// Whether what `forget` rewrites can be read: asked before a removal, so that a node that cannot drop what it kept
/// removes nothing.
pub(crate) fn check_readable(node: &Node) -> Result<()> {
    node.store().request_holds()?;
    node.store().request_seen()?;
    Ok(())
}

/// Drops every hold, and every record of what was seen, whose member, org and team `is_gone` names: what has left this
/// node keeps none.
fn forget(node: &Node, is_gone: impl Fn(&str, &str, &str) -> bool) -> Result<()> {
    let _order = node.hold_order();
    crate::request_talk::forget(node, &is_gone)?;
    let mut all = node.store().request_holds()?;
    let before = all.teams.len();
    all.teams.retain(|scope, _| {
        let parts: Vec<&str> = scope.split('/').collect();
        !matches!(parts[..], [member, org, team] if is_gone(member, org, team))
    });
    if all.teams.len() == before {
        return Ok(());
    }
    node.store().save_request_holds(&all)
}

/// The holds of a member who is removed from `org`, or turned into a seat.
pub(crate) fn forget_member(node: &Node, org: &Id, member: &Id) -> Result<()> {
    forget(node, |of, in_org, _| {
        of == member.as_str() && in_org == org.as_str()
    })
}

/// The holds of a team that is taken out of `org`.
pub(crate) fn forget_team(node: &Node, org: &Id, team: &Id) -> Result<()> {
    forget(node, |_, in_org, of| {
        in_org == org.as_str() && of == team.as_str()
    })
}

/// The holds of an org that is forgotten.
pub(crate) fn forget_org(node: &Node, org: &Id) -> Result<()> {
    forget(node, |_, of, _| of == org.as_str())
}

/// Whether a hold whose request is not listed is over at `now`. `has_both_turns` says that the list it is missing
/// from would have it on either turn.
fn is_over_unlisted(hold: &RequestHold, has_both_turns: bool, now: OffsetDateTime) -> bool {
    let Some(at) = clock::parse(hold.at.as_str()) else {
        return false;
    };
    if has_both_turns {
        return now - at >= Duration::minutes(DROPPED_AFTER_MINUTES);
    }
    let until = hold.until.as_ref();
    let until = until.and_then(|until| clock::parse(until.as_str()));
    // Past its time too, so that a request that comes back after it is told once more.
    let from = until.map_or(at, |until| until.max(at));
    now - from >= Duration::days(UNLISTED_ELSEWHERE_DAYS)
}

fn drop_unlisted(node: &Node, scope: &str, listed: &[Request], has_both_turns: bool) -> Result<()> {
    let now = node.now();
    drop_where(node, scope, |request, kept| {
        is_over_unlisted(&kept.hold, has_both_turns, now)
            && !listed.iter().any(|one| one.id == request)
    })
}

/// Drops the holds of requests that are gone. A team that cannot be read drops none.
async fn drop_gone(node: &Node, scope: &str, listing: Listing<'_>) -> Result<()> {
    match listing {
        Listing::Here(hosted) => match node.runtime().view_with_team_turn(hosted).await {
            Ok(view) => drop_unlisted(node, scope, &view.requests, true),
            Err(_) => Ok(()),
        },
        Listing::Elsewhere(listed) => drop_unlisted(node, scope, listed, false),
    }
}

/// Takes the caller's hold of `request` back. There may be none.
pub fn take_back(node: &Node, caller: &Caller, org: &Id, team: &Id, request: &str) -> Result<()> {
    let member = member_of(node, caller, org)?;
    drop_where(node, &scope(&member, org, team), |held, _| held == request)
}

/// Whether an envelope of `kind` on `target` is the decision that answers the held request.
fn is_answer(kept: &KeptHold, kind: EnvelopeKind, target: &str) -> bool {
    kept.answer_with.kind == kind && kept.answer_with.target == target
}

/// Ends the hold of what the caller has just answered or commented on. The decision is taken by then, so a record
/// that cannot be written fails nothing: the request stays held.
pub(crate) fn answered(
    node: &Node,
    caller: &Caller,
    org: &Id,
    team: &Id,
    kind: EnvelopeKind,
    target: &str,
) {
    let _ = member_of(node, caller, org).and_then(|member| {
        let scope = scope(&member, org, team);
        let mut order = node.hold_order();
        order.note(&scope, kind, target);
        drop_in_order(node, &scope, |_, kept| is_answer(kept, kind, target))
    });
}

/// `snapshot` with the requests the person holds at `now` moved from `mine` to `held`.
fn set_apart(
    snapshot: TeamSnapshot,
    holds: &BTreeMap<String, KeptHold>,
    now: OffsetDateTime,
) -> TeamSnapshot {
    let changed: Vec<_> = snapshot
        .view
        .requests
        .iter()
        .filter(|one| {
            snapshot.mine.contains(&one.id)
                && holds.get(&one.id).is_some_and(|kept| kept.changed(one))
        })
        .map(|one| one.id.clone())
        .collect();
    let held: BTreeMap<String, RequestHold> = snapshot
        .mine
        .iter()
        .filter_map(|id| {
            let kept = holds.get(id)?;
            (!changed.contains(id) && is_holding(&kept.hold, now))
                .then(|| (id.clone(), kept.hold.clone()))
        })
        .collect();
    let mine = snapshot.mine.iter();
    TeamSnapshot {
        mine: mine.filter(|id| !held.contains_key(*id)).cloned().collect(),
        held,
        changed,
        ..snapshot
    }
}

/// The requests of one team that `member` holds now, whichever turn they are on.
pub(crate) fn holding(node: &Node, member: &Id, org: &Id, team: &Id) -> Result<BTreeSet<String>> {
    let mut all = node.store().request_holds()?;
    let holds = all.teams.remove(&scope(member, org, team));
    let now = node.now();
    let holds = holds.into_iter().flatten();
    let held = holds.filter(|(_, kept)| is_holding(&kept.hold, now));
    Ok(held.map(|(request, _)| request).collect())
}

/// The caller's snapshot for a client that lists the held requests apart.
pub fn apart(
    node: &Node,
    caller: &Caller,
    org: &Id,
    team: &Id,
    snapshot: TeamSnapshot,
) -> Result<TeamSnapshot> {
    let member = member_of(node, caller, org)?;
    let mut all = node.store().request_holds()?;
    let holds = all.teams.remove(&scope(&member, org, team));
    Ok(set_apart(snapshot, &holds.unwrap_or_default(), node.now()))
}

/// What the push tells of `candidates`, the requests of one team that wait for `member`: a held one is left out, and
/// one whose time has come is told once more, under a key of its own. The holds of requests that are gone (by
/// `listing`) are dropped. A record that cannot be read holds nothing back: a request is told rather than lost.
pub(crate) async fn on_push(
    node: &Node,
    member: &Id,
    org: &Id,
    team: &Id,
    listing: Listing<'_>,
    requests: &[Request],
    candidates: Vec<Candidate>,
) -> crate::push::WaitingRequests {
    let scope = scope(member, org, team);
    let holds = node
        .store()
        .request_holds()
        .ok()
        .and_then(|mut all| all.teams.remove(&scope));
    if holds.is_some() {
        let _ = drop_gone(node, &scope, listing).await;
    }
    let comments = changed::comments(node, member, org, team, requests);
    let prefix = format!("{org}/{team}/");
    let now = node.now();
    let mut waiting = crate::push::WaitingRequests::default();
    for (one, waits_in_inbox) in candidates.into_iter().filter_map(|one| {
        let id = one.key.strip_prefix(&prefix)?;
        let request = requests.iter().find(|request| request.id == id)?;
        let held = holds.as_ref().and_then(|of_team| of_team.get(id));
        request_notice(one, request, held, &comments, member, now)
    }) {
        waiting.add(one, waits_in_inbox);
    }
    waiting
}

fn request_notice(
    one: Candidate,
    request: &Request,
    held: Option<&KeptHold>,
    comments: &BTreeMap<String, String>,
    member: &Id,
    now: OffsetDateTime,
) -> Option<(Candidate, bool)> {
    if held.is_some_and(|kept| kept.changed(request)) {
        return Some((updated(one, request), true));
    }
    if held.is_some_and(|kept| is_holding(&kept.hold, now)) {
        return None;
    }
    let revised = changed::since_comment(comments, request);
    if revised && held.is_some_and(|kept| kept.proposal.is_none()) {
        return Some((updated(one, request), true));
    }
    let in_talk = !revised && crate::request_talk::in_talk(request, member);
    if let Some(until) = held.and_then(|kept| kept.hold.until.as_ref()) {
        return Some((
            Candidate {
                key: format!("{}@{}", one.key, until.as_str()),
                ..one
            },
            !in_talk,
        ));
    }
    if revised {
        return Some((updated(one, request), true));
    }
    (!in_talk).then_some((one, true))
}

fn updated(one: Candidate, request: &Request) -> Candidate {
    Candidate {
        key: format!("{}@changed-{}", one.key, changed::proposal(request)),
        ..one
    }
}

#[cfg(test)]
mod tests;
