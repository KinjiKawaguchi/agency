//! Push notifications for the owner (docs/protocol.md, "Push notifications"). The owner's app registers
//! its APNs device tokens and the kinds it wants; the node notifies each of them once when a request
//! starts waiting for the owner, a device asks to be added, or a decision of the owner's is refused.
//! Only titles and labels leave the node, and none when `push.hideTitles` is set.
use crate::error::{Error, Result};
use crate::guests::Caller;
use crate::holds::Listing;
use crate::node::Node;
pub use crate::notice::{Notice, NoticeKind};
use crate::push_devices::check_device;
use crate::push_events::{
    decision_candidates, device_candidates, recovery_candidates, reply_candidates,
    root_change_candidates,
};
use crate::push_retries::{failure_of, retry_failed, Destination, Retry};
use crate::push_rules::{rule_candidates, told_rule_candidates};
use crate::push_team_nodes::team_node_candidates;
use crate::push_units::unit_candidates;
use crate::views::{mine, runtime_view, Reader, Replica};
use crate::web_push::{failure_at, record_sends, Sent};
use agency_proto::client::{
    default_push_events, GuestRef, PushEvent, PushToken, PushTokenInput, PushTokenList,
};
use agency_proto::clock;
use agency_proto::digest::sha256_hex;
use agency_proto::view::Request;
use agency_proto::{Id, OrgDefinition, Timestamp};
use serde::{Deserialize, Serialize};

/// The most tokens kept; the oldest is dropped first.
pub const MAX_TOKENS: usize = 20;
/// How many notified keys of each kind are remembered.
pub const NOTIFIED_KEPT: usize = 1000;
/// Marks a notified list that has seen device requests and refused decisions. A list without it is from
/// a node that only notified requests: the device requests and refusals it finds the first time are
/// recorded and not sent, so an upgrade does not announce the past.
pub(crate) const KINDS_MARKER: &str = "baseline/device-decision";
/// Told once the notified list has the agents' versions of the orgs that were there when the node first looked at them: a
/// node that has this marker tells the next one, and one that has not only records them, so nothing old is told.
pub(crate) const UNIT_MARKER: &str = "baseline/unit";
/// Marks a notified list that has seen agents' replies. A list without it is from a node that did not tell of
/// replies: the replies it finds the first time are recorded and not sent, so an upgrade does not announce the past.
pub(crate) const REPLY_MARKER: &str = "baseline/reply";

/// The least time between two pushes that only wake the iPhones to read the desk. iOS throttles background
/// pushes, and a few an hour is what Apple advises; a change inside the window goes at its end.
pub const REFRESH_FLOOR_MINUTES: i64 = 15;

/// What the iPhones were last woken for: the requests that waited for the owner then (`org/team/request`,
/// sorted), and when. It is how a change of the desk is told from no change, and how often one is sent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeskRefresh {
    pub waiting: Vec<String>,
    pub at: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PushError {
    /// The token is no longer valid; it is removed.
    Gone,
    /// Sending failed now; the request is tried again on the next pass.
    Failed(String),
}

/// A device token as hex, lowercased: an even number of 32 to 200 hex characters.
fn check_token(raw: &str) -> Result<String> {
    let token = raw.trim().to_ascii_lowercase();
    let is_hex = token.bytes().all(|b| b.is_ascii_hexdigit());
    if !is_hex || !(32..=200).contains(&token.len()) || !token.len().is_multiple_of(2) {
        return Err(Error::bad_request(
            "the token must be hex, 32 to 200 characters",
        ));
    }
    Ok(token)
}

/// The kinds a token gets: `request` only when it names none (absent), none for an empty list, each kind
/// once, in the order `request`, `device`, `decision`.
pub(crate) fn normal_events(events: Option<Vec<PushEvent>>) -> Vec<PushEvent> {
    let Some(mut events) = events else {
        return default_push_events();
    };
    events.sort();
    events.dedup();
    events
}

/// What a DELETE can name instead of a whole token: the first 16 characters of the token's SHA-256, as hex.
fn token_id(token: &str) -> String {
    sha256_hex(token.as_bytes())[..16].to_owned()
}

/// Registers a device token, or updates its environment, label, kinds, and device.
pub fn register_push_token(node: &Node, input: PushTokenInput) -> Result<PushToken> {
    register_push_token_as(node, &Caller::Owner, input)
}

/// `register_push_token` for the caller: a guest's token is kept as the guest's and gets only request
/// notices, and a token kept as someone else's (the owner's, or another guest's) is not taken over.
pub fn register_push_token_as(
    node: &Node,
    caller: &Caller,
    input: PushTokenInput,
) -> Result<PushToken> {
    let token = check_token(&input.token)?;
    let guest = caller.guest_of();
    let device = check_device(node, guest.as_ref(), input.device)?;
    let label = input.label.trim().to_owned();
    if !(1..=80).contains(&label.chars().count()) || label.chars().any(char::is_control) {
        return Err(Error::bad_request("the label is 1 to 80 characters"));
    }
    let registered_at =
        Timestamp::parse(&node.now_text()).map_err(|error| Error::internal(error.to_string()))?;
    // Read once: what was known of this token, and the list the entry goes into.
    let kept = node.store().push_tokens()?;
    let known = kept.iter().find(|one| one.token == token).cloned();
    if known.as_ref().is_some_and(|one| one.guest != guest) {
        return Err(Error::new(
            crate::error::ErrorKind::Conflict,
            "this app is registered for someone else on this node",
        ));
    }
    let entry = PushToken {
        id: token_id(&token),
        token,
        environment: input.environment,
        label,
        registered_at,
        events: caller.events(normal_events(input.events)),
        // What APNs last did with this token is kept when the app registers it again.
        last_succeeded_at: known.as_ref().and_then(|one| one.last_succeeded_at.clone()),
        last_failure: known.and_then(|one| one.last_failure),
        guest,
        device,
    };
    let mut tokens: Vec<PushToken> = kept
        .into_iter()
        .filter(|one| one.token != entry.token)
        .collect();
    tokens.push(entry.clone());
    let start = tokens.len().saturating_sub(MAX_TOKENS);
    node.store().save_push_tokens(&tokens[start..])?;
    Ok(entry)
}

/// Removes a device token, named by the token or by its `id`. Removing an unknown one is not an error.
pub fn remove_push_token(node: &Node, raw: &str) -> Result<()> {
    remove_push_token_as(node, &Caller::Owner, raw)
}

/// Removes one of the caller's own tokens, named by the token or by its `id`; another's, like an unknown
/// one, is left as it is.
pub fn remove_push_token_as(node: &Node, caller: &Caller, raw: &str) -> Result<()> {
    let named = raw.trim().to_ascii_lowercase();
    let is_id = named.len() == token_id("").len() && named.bytes().all(|b| b.is_ascii_hexdigit());
    let token = if is_id { None } else { Some(check_token(raw)?) };
    let is_named = |one: &str| match &token {
        Some(token) => one == token,
        None => token_id(one) == named,
    };
    let guest = caller.guest_of();
    let gone: Vec<String> = node
        .store()
        .push_tokens()?
        .into_iter()
        .filter(|one| one.guest == guest && is_named(&one.token))
        .map(|one| one.token)
        .collect();
    remove_tokens(node, &gone)
}

pub(crate) fn remove_tokens(node: &Node, gone: &[String]) -> Result<()> {
    // Nothing to remove writes nothing: a send to a destination that took it changes no file.
    if gone.is_empty() {
        return Ok(());
    }
    let kept: Vec<PushToken> = node
        .store()
        .push_tokens()?
        .into_iter()
        .filter(|one| !gone.contains(&one.token))
        .collect();
    node.store().save_push_tokens(&kept)
}

/// The registered tokens, each shortened to its last 8 characters and named by its `id`.
pub fn push_tokens(node: &Node) -> Result<PushTokenList> {
    push_tokens_of(node, &Caller::Owner)
}

/// The caller's own tokens (the owner's, or one guest's), each shortened to its last 8 characters.
pub fn push_tokens_of(node: &Node, caller: &Caller) -> Result<PushTokenList> {
    let guest = caller.guest_of();
    let shorten = |one: PushToken| PushToken {
        id: token_id(&one.token),
        token: one.token[one.token.len().saturating_sub(8)..].to_owned(),
        ..one
    };
    Ok(PushTokenList {
        tokens: node
            .store()
            .push_tokens()?
            .into_iter()
            .filter(|one| one.guest == guest)
            .map(shorten)
            .collect(),
    })
}

/// Something to notify about, and its key in the notified list.
pub struct Candidate {
    pub key: String,
    pub notice: Notice,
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
) -> Result<Vec<Candidate>> {
    let org = &definition.org;
    let Some(person) = definition.member(&node.account()) else {
        return Ok(vec![]);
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
            return Ok(vec![]);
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
    Ok(crate::holds::on_push(node, &person.id, org, team, listing, waiting).await)
}

/// Requests that are `person`'s to decide in a team on this node, by the same rule as `TeamSnapshot.mine`.
pub(crate) async fn waiting_in_hosted(
    node: &Node,
    definition: &OrgDefinition,
    hosted: &crate::config::HostedTeam,
    person: &Id,
    is_hidden: bool,
) -> Vec<Candidate> {
    let Ok(view) = runtime_view(node, hosted).await else {
        return vec![];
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
    crate::holds::on_push(node, person, org, team, listing, waiting).await
}

async fn waiting_for_owner(node: &Node, is_hidden: bool) -> Result<Vec<Candidate>> {
    let mut all = vec![];
    for doc in node.store().read_orgs()? {
        for place in doc.body.teams() {
            all.extend(waiting_in(node, &doc.body, &place.id, is_hidden).await?);
        }
    }
    Ok(all)
}

/// What one pass sent, and the failures to report.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Pass {
    pub sent: usize,
    pub failures: Vec<String>,
    /// The recoveries this pass found started, worded for the node's log: a channel that is never empty,
    /// for a node with no device registered.
    pub recoveries: Vec<String>,
}

/// What sending one notice to one kind of destination came to.
#[derive(Default)]
struct Outcome {
    wanting: usize,
    accepted: bool,
    gone: Vec<String>,
    /// The destinations that failed and are not gone: they are tried again, alone.
    failed: Vec<String>,
}

impl Outcome {
    fn record(&mut self, id: &str, answer: Result<(), PushError>, pass: &mut Pass) {
        match answer {
            Ok(()) => self.accepted = true,
            Err(PushError::Gone) => self.gone.push(id.to_owned()),
            Err(PushError::Failed(why)) => {
                pass.failures.push(why);
                self.failed.push(id.to_owned());
            }
        }
    }
}

async fn send_to_tokens(
    node: &Node,
    notice: &Notice,
    whose: Option<&GuestRef>,
    pass: &mut Pass,
) -> Result<Outcome> {
    let all = node.store().push_tokens()?;
    let mut devices = crate::push_devices::CurrentDevices::new(node);
    let mut wanting: Vec<&PushToken> = vec![];
    for token in &all {
        let is_wanted = token.guest.as_ref() == whose && notice.is_wanted_by(&token.events);
        // A registration of a device the orgs no longer list gets nothing, whether or not it was dropped yet.
        if is_wanted && devices.holds(whose, token.device.as_ref())? {
            wanting.push(token);
        }
    }
    let mut outcome = Outcome {
        wanting: wanting.len(),
        ..Outcome::default()
    };
    let mut results: Vec<(String, Result<(), PushError>)> = vec![];
    for token in wanting {
        let answer = node.notifier().send(token, notice).await;
        results.push((token.token.clone(), answer.clone()));
        outcome.record(&token.token, answer, pass);
    }
    record_token_sends(node, &results)?;
    remove_tokens(node, &outcome.gone)?;
    Ok(outcome)
}

async fn send_to_browsers(
    node: &Node,
    notice: &Notice,
    whose: Option<&GuestRef>,
    pass: &mut Pass,
) -> Result<Outcome> {
    let wanting = crate::web_push::wanting(node, notice, whose)?;
    let mut outcome = Outcome {
        wanting: wanting.len(),
        ..Outcome::default()
    };
    let answers = node.notifier().send_web_many(&wanting, notice).await;
    let results: Vec<(&str, Sent<'_>)> = wanting
        .iter()
        .zip(&answers)
        .filter_map(|(subscription, answer)| Some((subscription.id.as_str(), sent_of(answer)?)))
        .collect();
    record_sends(node, &results)?;
    for (subscription, answer) in wanting.iter().zip(answers) {
        outcome.record(&subscription.id, answer, pass);
    }
    crate::web_push::remove_subscriptions(node, &outcome.gone)?;
    Ok(outcome)
}

/// How an answer of a push service is kept in the subscription's record; a subscription that is gone is removed, not recorded.
pub(crate) fn sent_of(answer: &std::result::Result<(), PushError>) -> Option<Sent<'_>> {
    match answer {
        Ok(()) => Some(Sent::Taken),
        Err(PushError::Failed(why)) => Some(Sent::NotTaken(why)),
        Err(PushError::Gone) => None,
    }
}

/// Keeps, for each token, when APNs last took a notice and when it last did not (and why), as the browsers' record
/// does; a token APNs calls gone is removed and not recorded. One write for all the results of a pass.
pub(crate) fn record_token_sends(
    node: &Node,
    results: &[(String, Result<(), PushError>)],
) -> Result<()> {
    if results.is_empty() {
        return Ok(());
    }
    let at =
        Timestamp::parse(&node.now_text()).map_err(|error| Error::internal(error.to_string()))?;
    let mut all = node.store().push_tokens()?;
    let mut changed = false;
    for (token, answer) in results {
        let (Some(one), Some(sent)) = (
            all.iter_mut().find(|one| &one.token == token),
            sent_of(answer),
        ) else {
            continue;
        };
        match sent {
            Sent::Taken => one.last_succeeded_at = Some(at.clone()),
            Sent::NotTaken(reason) => one.last_failure = Some(failure_at(&at, reason)),
        }
        changed = true;
    }
    if changed {
        node.store().save_push_tokens(&all)?;
    }
    Ok(())
}

/// Sends one notice to every token and browser subscription of `whose` (the owner's for `None`, else that
/// guest's) that wants its kind. It counts as delivered
/// if any of them took it, or if none wants it (including when none is registered), or if the ones that
/// wanted it are gone; otherwise it is tried again on the next pass. Tokens APNs no longer accepts, and
/// subscriptions a push service says are gone, are removed.
pub async fn send_to_all(
    node: &Node,
    notice: &Notice,
    whose: Option<&GuestRef>,
    pass: &mut Pass,
) -> Result<Delivery> {
    let tokens = send_to_tokens(node, notice, whose, pass).await?;
    let browsers = send_to_browsers(node, notice, whose, pass).await?;
    let wanting = tokens.wanting + browsers.wanting;
    let gone = tokens.gone.len() + browsers.gone.len();
    let failed = tokens
        .failed
        .into_iter()
        .map(Destination::Token)
        .chain(browsers.failed.into_iter().map(Destination::Browser))
        .collect();
    Ok(Delivery {
        is_done: wanting == 0 || tokens.accepted || browsers.accepted || gone == wanting,
        reached_iphone: tokens.accepted,
        failed,
    })
}

/// What sending one notice came to.
pub struct Delivery {
    /// Delivered, or nobody wants it; otherwise it is tried again on the next pass.
    pub is_done: bool,
    /// The destinations that failed to take it, to be sent it again alone.
    failed: Vec<Destination>,
    /// An iPhone took it. A request's alert wakes the app (`content-available`), so the desk it asked about
    /// needs no push of its own.
    reached_iphone: bool,
}

/// Wakes every registered iPhone to read the desk, and says whether that is done: it is when one took it,
/// when none is registered, or when all that were are gone. Tokens APNs no longer accepts are removed.
async fn wake_iphones(node: &Node, pass: &mut Pass) -> Result<bool> {
    // The owner's desk: a guest's app reads its own on its own schedule.
    let tokens: Vec<PushToken> = node
        .store()
        .push_tokens()?
        .into_iter()
        .filter(|token| token.guest.is_none())
        .collect();
    let mut outcome = Outcome {
        wanting: tokens.len(),
        ..Outcome::default()
    };
    let mut results: Vec<(String, Result<(), PushError>)> = vec![];
    for token in &tokens {
        let answer = node.notifier().send_desk_changed(token).await;
        results.push((token.token.clone(), answer.clone()));
        outcome.record(&token.token, answer, pass);
    }
    record_token_sends(node, &results)?;
    remove_tokens(node, &outcome.gone)?;
    // With no token registered nothing is wanted and nothing is gone either: 0 is 0, and it counts as done.
    Ok(outcome.accepted || outcome.gone.len() == outcome.wanting)
}

/// Whether the iPhones were woken long enough ago to be woken again.
fn is_refresh_due(last: &DeskRefresh, now: clock::OffsetDateTime) -> bool {
    match clock::parse(&last.at) {
        Some(at) => now - at >= clock::Duration::minutes(REFRESH_FLOOR_MINUTES),
        None => true,
    }
}

/// Wakes the iPhones when the requests that wait for the owner changed (one started waiting, or one was
/// decided and left), so that the widgets show them while the app is closed. The push carries nothing of
/// the desk. It goes at once after a quiet time and at most once in `REFRESH_FLOOR_MINUTES`: a change
/// inside the window stays pending and goes when it ends. A request's alert that reached an iPhone
/// already woke it, so that change needs no push. A push that fails restarts the window, with the change still
/// pending. The first pass only records.
async fn refresh_desks(
    node: &Node,
    waiting: Vec<String>,
    was_woken: bool,
    pass: &mut Pass,
) -> Result<()> {
    let now = node.now();
    let record = |waiting: Vec<String>| {
        node.store().save_desk_refresh(&DeskRefresh {
            waiting,
            at: clock::format(now),
        })
    };
    let Some(last) = node.store().desk_refresh()? else {
        return record(waiting);
    };
    if was_woken {
        return record(waiting);
    }
    if last.waiting == waiting || !is_refresh_due(&last, now) {
        return Ok(());
    }
    if wake_iphones(node, pass).await? {
        return record(waiting);
    }
    // It failed (APNs is down, or refused): the change stays pending, and the window restarts, so that a node whose
    // pushes fail asks again after the floor and not at every pass, which is what the floor is for.
    node.store().save_desk_refresh(&DeskRefresh {
        waiting: last.waiting,
        at: clock::format(now),
    })
}

/// Whether the node leaves titles and labels out of every notification: one meaning for APNs and Web
/// Push alike, since both go through a service that is not the node's own.
pub(crate) fn is_hiding_titles(node: &Node) -> bool {
    let config = node.config();
    config.hide_titles || config.push.is_some_and(|push| push.hide_titles)
}

/// The kind a notified key belongs to, which decides how many of them are kept.
fn kind_of_key(key: &str) -> u8 {
    match key {
        KINDS_MARKER | REPLY_MARKER | UNIT_MARKER => 3,
        _ if key.starts_with("reply/") => 4,
        _ if key.starts_with("device/") => 1,
        _ if key.starts_with("decision/") => 2,
        _ if key.starts_with("node/") => 5,
        _ if key.starts_with("unit/") => 6,
        _ if key.starts_with("rule/") => 7,
        _ => 0,
    }
}

/// The newest `NOTIFIED_KEPT` keys of each kind, in order, and the marker, so a burst of one kind never
/// pushes out the keys of another (a request still waiting would be announced again).
fn trimmed(keys: Vec<String>) -> Vec<String> {
    let mut seen = [0usize; 8];
    let mut kept: Vec<String> = keys
        .into_iter()
        .rev()
        .filter(|key| {
            let kind = usize::from(kind_of_key(key));
            seen[kind] += 1;
            kind == 3 || seen[kind] <= NOTIFIED_KEPT
        })
        .collect();
    kept.reverse();
    kept
}

/// What sending the fresh candidates came to.
struct Fresh {
    /// A request's alert reached an iPhone, which then reads its desk on its own.
    was_woken: bool,
    /// The destinations that failed to take a notice, each to be sent it again alone.
    failed: Vec<Retry>,
}

/// Sends each fresh candidate with the badge. A notice is told once it has been tried, so its key goes to
/// `notified` whatever came of it: a destination that failed has its own retry (`failed`), and one that took
/// it is never sent it again.
async fn send_fresh(
    node: &Node,
    fresh: Vec<Candidate>,
    badge: u32,
    notified: &mut Vec<String>,
    pass: &mut Pass,
) -> Result<Fresh> {
    let mut sent = Fresh {
        was_woken: false,
        failed: vec![],
    };
    for one in fresh {
        let notice = Notice {
            badge,
            ..one.notice
        };
        if let NoticeKind::Recovery {
            org,
            takes_effect_at,
            ..
        } = &notice.kind
        {
            let (title, body) = crate::notice::recovery_text(org, takes_effect_at.as_deref());
            pass.recoveries.push(format!("{title}. {body}"));
        }
        let delivery = send_to_all(node, &notice, None, pass).await?;
        if delivery.is_done {
            pass.sent += 1;
        }
        notified.push(one.key.clone());
        sent.failed.extend(
            delivery
                .failed
                .into_iter()
                .map(|destination| failure_of(&one.key, destination, node.now())),
        );
        if matches!(notice.kind, NoticeKind::Request { .. }) && delivery.reached_iphone {
            sent.was_woken = true;
        }
    }
    Ok(sent)
}

/// Notifies the owner of whatever started waiting since the last pass, and each guest with a destination
/// here of its own requests (`guest_push`).
pub async fn notify_waiting(node: &Node) -> Result<Pass> {
    crate::push_devices::drop_removed_devices(node)?;
    let mut pass = notify_owner(node).await?;
    crate::guest_push::notify_guests(node, &mut pass).await?;
    Ok(pass)
}

/// Notifies the owner of whatever started waiting since the last pass: requests, device requests, and
/// refused decisions. The first pass of a node with an empty data directory only records what is there,
/// so nothing old is sent.
async fn notify_owner(node: &Node) -> Result<Pass> {
    let is_hidden = is_hiding_titles(node);
    let requests = waiting_for_owner(node, is_hidden).await?;
    let badge = u32::try_from(requests.len()).unwrap_or(u32::MAX);
    let mut waiting: Vec<String> = requests.iter().map(|one| one.key.clone()).collect();
    waiting.sort();
    let mut others = device_candidates(node, is_hidden);
    others.extend(root_change_candidates(node, is_hidden)?);
    others.extend(crate::push_events::approval_candidates(node, is_hidden)?);
    others.extend(decision_candidates(node, is_hidden)?);
    let replies = reply_candidates(node, is_hidden).await?;
    let units = unit_candidates(node, is_hidden)?;
    let rules = rule_candidates(node, is_hidden);
    let told_rules = told_rule_candidates(node, is_hidden);
    let Some(mut notified) = node.store().notified()? else {
        let mut keys: Vec<String> = requests.into_iter().map(|one| one.key).collect();
        keys.extend(rules.into_iter().map(|one| one.key));
        keys.extend(others.into_iter().map(|one| one.key));
        keys.extend(replies.into_iter().map(|one| one.key));
        keys.extend(units.into_iter().map(|one| one.key));
        keys.push(KINDS_MARKER.to_owned());
        keys.push(REPLY_MARKER.to_owned());
        keys.push(UNIT_MARKER.to_owned());
        node.store().save_desk_refresh(&DeskRefresh {
            waiting,
            at: clock::format(node.now()),
        })?;
        // A recovery is told on the first pass too: the owner can cancel it only while it waits.
        let mut pass = Pass::default();
        let told = send_fresh(
            node,
            recovery_candidates(node)?,
            badge,
            &mut keys,
            &mut pass,
        )
        .await?;
        node.store().save_push_retries(&told.failed)?;
        let keys = trimmed(keys);
        node.store().save_notified(&keys)?;
        crate::push_rules::told(node, &keys).await?;
        return Ok(pass);
    };
    // Read before anything is sent: a pass that fails after it sent would send the same notices again at the next.
    let earlier = node.store().push_retries()?;
    let is_upgrade = !notified.iter().any(|key| key == KINDS_MARKER);
    let mut pass = Pass::default();
    let mut candidates = requests;
    candidates.extend(recovery_candidates(node)?);
    // An outage that is going on is told whenever it is found: it is not news from the past.
    candidates.extend(team_node_candidates(node, is_hidden, &notified)?);
    if is_upgrade {
        notified.extend(others.into_iter().map(|one| one.key));
        notified.push(KINDS_MARKER.to_owned());
    } else {
        candidates.extend(others);
    }
    if notified.iter().any(|key| key == REPLY_MARKER) {
        candidates.extend(replies);
    } else {
        notified.extend(replies.into_iter().map(|one| one.key));
        notified.push(REPLY_MARKER.to_owned());
    }
    if notified.iter().any(|key| key == UNIT_MARKER) {
        candidates.extend(units);
    } else {
        notified.extend(units.into_iter().map(|one| one.key));
        notified.push(UNIT_MARKER.to_owned());
    }
    // A breaking's notice is news by its claim, which the record makes only for a breaking it saw start: no marker.
    candidates.extend(rules);
    let fresh: Vec<Candidate> = candidates
        .iter()
        .filter(|one| !notified.contains(&one.key))
        .map(|one| Candidate {
            key: one.key.clone(),
            notice: one.notice.clone(),
        })
        .collect();
    // A told breaking's notice is no news, but a destination that failed to take it is sent it again while it is open.
    let candidates_now: Vec<Candidate> = candidates.into_iter().chain(told_rules).collect();
    let sent = send_fresh(node, fresh, badge, &mut notified, &mut pass).await?;
    // The retries of earlier passes go before this pass's failures are added, so that nothing fails twice in a pass.
    let retried = retry_failed(
        node,
        &candidates_now,
        badge,
        earlier,
        sent.failed,
        &mut pass,
    )
    .await?;
    let was_woken = sent.was_woken || retried.reached_iphone;
    let notified = trimmed(notified);
    node.store().save_notified(&notified)?;
    crate::push_rules::told(node, &notified).await?;
    refresh_desks(node, waiting, was_woken, &mut pass).await?;
    Ok(pass)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_burst_of_one_kind_does_not_push_out_the_keys_of_another() {
        let mut keys = vec!["acme/app/r-1".to_owned(), KINDS_MARKER.to_owned()];
        keys.extend((0..NOTIFIED_KEPT + 5).map(|n| format!("decision/{n}")));
        keys.push("device/d-1".to_owned());
        let kept = trimmed(keys);
        assert!(
            kept.contains(&"acme/app/r-1".to_owned()),
            "a request still waiting"
        );
        assert!(kept.contains(&KINDS_MARKER.to_owned()) && kept.contains(&"device/d-1".to_owned()));
        let decisions: Vec<&String> = kept
            .iter()
            .filter(|key| key.starts_with("decision/"))
            .collect();
        assert_eq!(decisions.len(), NOTIFIED_KEPT);
        assert_eq!(
            decisions[0], "decision/5",
            "the oldest of the kind go first"
        );
    }

    #[test]
    fn a_burst_of_requests_does_not_push_out_the_key_of_a_team_node_outage_that_is_open() {
        let gone = "node/gone/acme/0123456789abcdef/2026-11-24T12:00:00Z".to_owned();
        let mut keys = vec![gone.clone()];
        keys.extend((0..NOTIFIED_KEPT + 5).map(|n| format!("acme/app/r-{n}")));
        let kept = trimmed(keys);
        assert!(kept.contains(&gone), "an outage still told of but not over");
        let mut outages = vec![];
        outages.extend((0..NOTIFIED_KEPT + 5).map(|n| format!("node/gone/acme/{n:016x}/s")));
        outages.push("acme/app/r-1".to_owned());
        let kept = trimmed(outages);
        assert!(
            kept.contains(&"acme/app/r-1".to_owned()),
            "a request still waiting"
        );
        assert_eq!(
            kept.iter().filter(|key| key.starts_with("node/")).count(),
            NOTIFIED_KEPT,
            "the newest of the kind"
        );
    }

    /// A breaking's key is kept while its breaking is open: were it pushed out, the breaking would be told again.
    #[test]
    fn a_burst_of_requests_and_a_burst_of_broken_rules_keep_each_others_keys() {
        let rule = "rule/acme/app/deps/critical/2026-11-24T12:00:00Z".to_owned();
        let mut keys = vec![rule.clone()];
        keys.extend((0..NOTIFIED_KEPT + 5).map(|n| format!("acme/app/r-{n}")));
        assert!(trimmed(keys).contains(&rule), "a breaking still open");
        let mut rules = vec!["acme/app/r-1".to_owned()];
        rules.extend((0..NOTIFIED_KEPT + 5).map(|n| format!("rule/acme/app/deps/critical/{n}")));
        let kept = trimmed(rules);
        assert!(
            kept.contains(&"acme/app/r-1".to_owned()),
            "a request still waiting"
        );
        assert_eq!(
            kept.iter().filter(|key| key.starts_with("rule/")).count(),
            NOTIFIED_KEPT
        );
    }

    #[test]
    fn a_burst_of_requests_never_pushes_out_the_markers() {
        let markers = [KINDS_MARKER, REPLY_MARKER, UNIT_MARKER].map(str::to_owned);
        let mut keys = markers.to_vec();
        keys.extend((0..NOTIFIED_KEPT + 5).map(|n| format!("acme/app/r-{n}")));
        let kept = trimmed(keys);
        for marker in &markers {
            assert!(kept.contains(marker), "{marker}");
        }
    }

    #[test]
    fn a_burst_of_requests_does_not_push_out_the_key_of_a_unit_notice() {
        let unit = "unit/acme/app/2026-11-24T12/change".to_owned();
        let mut keys = vec![unit.clone()];
        keys.extend((0..NOTIFIED_KEPT + 5).map(|n| format!("acme/app/r-{n}")));
        assert!(trimmed(keys).contains(&unit), "a unit notice told of");
    }

    #[test]
    fn a_burst_of_replies_does_not_push_out_a_waiting_requests_key() {
        let mut keys = vec!["acme/app/r-1".to_owned(), REPLY_MARKER.to_owned()];
        keys.extend((0..NOTIFIED_KEPT + 5).map(|n| format!("reply/acme/app/y-{n}")));
        let kept = trimmed(keys);
        assert!(
            kept.contains(&"acme/app/r-1".to_owned()),
            "a request still waiting"
        );
        assert!(kept.contains(&REPLY_MARKER.to_owned()), "the marker");
        assert_eq!(
            kept.iter().filter(|key| key.starts_with("reply/")).count(),
            NOTIFIED_KEPT
        );
    }
}
