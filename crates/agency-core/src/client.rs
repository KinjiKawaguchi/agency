//! The Client API's use cases: what the node's own account sees and decides through a client.
//! Only orgs the account belongs to are visible; anything else is reported as not found.
use crate::config::{HostedTeam, NodeConfig};
use crate::decisions::{DecisionNote, DecisionRecord};
use crate::error::{Error, ErrorKind, Result};
use crate::guests::Caller;
use crate::kept::{keep_signed, Kept};
use crate::node::Node;
use crate::orgs::is_root;
use crate::outbox::Parcel;
use crate::push::is_hiding_titles;
use crate::views::{
    addressed_party, mine, remote_addressed_party, runtime_view, viewer_name, waiting_on_viewer,
    Reader, Replica,
};
use crate::waits_on;
use agency_proto::client::{
    home_node_origin, AccountRef, DecisionEntry, DecisionLog, DecisionOutcome, DecisionResult,
    DecisionState, Funding, HomeNode, Me, OrgRef, SignedDecisionInput, SnapshotSource,
    StartedRecovery, TeamLocation, TeamRef, TeamSnapshot, UsageWindow, MAX_NOTE,
};
use agency_proto::clock;
use agency_proto::evaluation::is_repository;
use agency_proto::org::{SignedOrg, TeamPlace};
use agency_proto::view::AnswersFor;
use agency_proto::waits_on::WaitsOn;
use agency_proto::{Id, OrgDefinition, Person, PublicKey, TeamView, Timestamp};
use std::collections::BTreeMap;

/// The org, if the node's account is a member of it.
pub(crate) fn membership(node: &Node, org: &Id) -> Result<(SignedOrg, Person)> {
    membership_of(node, &Caller::Owner, org)
}

/// The org's definition and the caller's entry in it; not found when the caller is not a member there.
pub(crate) fn membership_of(node: &Node, caller: &Caller, org: &Id) -> Result<(SignedOrg, Person)> {
    let not_found = || Error::not_found("not found");
    if !caller.is_in(org) {
        return Err(not_found());
    }
    let doc = node.store().load_org(org)?.ok_or_else(not_found)?;
    let person = doc
        .body
        .member(&caller.account(node))
        .cloned()
        .ok_or_else(not_found)?;
    Ok((doc, person))
}

pub(crate) fn team_ref(
    node: &Node,
    org: &Id,
    place: &TeamPlace,
    person: &Person,
) -> Result<TeamRef> {
    let (location, viewer) = match node.hosted(org, &place.id) {
        Some(hosted) => (TeamLocation::Local, viewer_name(&hosted, &person.id)),
        None => (
            TeamLocation::Remote,
            node.store()
                .load_replica(org, &place.id)?
                .and_then(|replica| replica.viewer),
        ),
    };
    Ok(TeamRef {
        id: place.id.clone(),
        label: place.label.clone(),
        location,
        viewer,
        repository: None,
    })
}

/// The team as the node's owner reads it: `team_ref` and the repository a client links a bare `#123` to. A guest's
/// `Me` is built with `team_ref` alone, since a repository's name is the owner's to give out.
fn owner_team_ref(node: &Node, org: &Id, place: &TeamPlace, person: &Person) -> Result<TeamRef> {
    Ok(TeamRef {
        repository: node
            .hosted(org, &place.id)
            .and_then(|hosted| repository_of(&hosted)),
        ..team_ref(node, org, place, person)?
    })
}

/// The repository a client links a bare `#123` to: the team's only one, on github.com. A team with none or several has no
/// such repository, one on a GitHub Enterprise Server is not on the host a client links to, and a name not written
/// `owner/name` (a typo in the configuration) is not one a client can link.
fn repository_of(team: &crate::config::HostedTeam) -> Option<String> {
    let site = team.delivery_source()?;
    match site.repos.as_slice() {
        [only] if site.host.is_none() && is_linkable(only) => Some(only.clone()),
        _ => None,
    }
}

/// Whether a client can build a link from `name`: written `owner/name` as the configuration's own check has it, and
/// neither part a path step (`..` would send the link somewhere else on the host).
fn is_linkable(name: &str) -> bool {
    is_repository(name) && !name.split('/').any(|part| matches!(part, "." | ".."))
}

fn funding(node: &Node) -> Vec<Funding> {
    let sources = node.config().funding;
    let funded = sources.into_iter().map(|source| {
        let (windows, read_at) = node.funding().usage(&source);
        let windows = windows
            .into_iter()
            .map(|window| UsageWindow {
                forecast: crate::funding_window::forecast_window(&window, node.now()),
                ..window
            })
            .collect();
        Funding {
            id: source.id,
            label: source.label,
            kind: source.kind,
            windows,
            read_at,
        }
    });
    funded.collect()
}

pub fn me(node: &Node) -> Result<Me> {
    let config = node.config();
    let fingerprint = node.key().public().fingerprint();
    let account = AccountRef {
        id: config.account.id.clone(),
        label: config.account.label.clone(),
        fingerprint,
    };
    let mut orgs = vec![];
    for doc in node.store().read_orgs()? {
        if let Some(org) = org_ref(node, &config.account.id, &doc)? {
            orgs.push(org);
        }
    }
    Ok(Me {
        account,
        orgs,
        funding: funding(node),
        hides_titles: is_hiding_titles(node),
        node_id: agency_proto::client::node_id(&config.url),
        home_nodes: None,
        root_changes: None,
        root_approvals: None,
        team_node_notices: None,
        guest: None,
        supports_request_groups: false,
    })
}

/// The org as the account `account` is in it, if it is a member of it.
fn org_ref(node: &Node, account: &Id, doc: &SignedOrg) -> Result<Option<OrgRef>> {
    let Some(person) = doc.body.member(account).cloned() else {
        return Ok(None);
    };
    let teams = doc
        .body
        .teams()
        .map(|place| owner_team_ref(node, &doc.body.org, &place, &person))
        .collect::<Result<Vec<_>>>()?;
    Ok(Some(OrgRef {
        id: doc.body.org.clone(),
        label: doc.body.label.clone(),
        is_root: is_root(node, doc),
        teams,
        recovery: started_recovery(node, doc)?,
        recovery_key: Some(crate::recovery_key_state::state(node, doc)?),
    }))
}

/// The recovery of `doc` that waits, if one does.
fn started_recovery(node: &Node, doc: &SignedOrg) -> Result<Option<StartedRecovery>> {
    let Some(pending) = doc.body.root.pending.as_ref() else {
        return Ok(None);
    };
    Ok(Some(StartedRecovery {
        takes_effect_at: crate::orgs::recovery_takes_effect(node, doc)?.map(clock::format),
        new_root_key: pending.public_key.as_ref().map(PublicKey::fingerprint),
        replaces_recovery_key: pending.recovery.is_some(),
    }))
}

/// The current definition of an org the account belongs to.
pub fn org_definition(node: &Node, org: &Id) -> Result<OrgDefinition> {
    // An org written in units is shown to a client as the departments and teams it was before, which every client
    // decodes (the chart route is where a client reads the units).
    membership(node, org).map(|(doc, _)| doc.body.to_departments_and_teams())
}

fn timestamp(raw: Option<&str>) -> Option<Timestamp> {
    raw.and_then(|raw| Timestamp::parse(raw).ok())
}

/// A team's view: read from the runtime for a team on this node, or the last replica otherwise.
pub async fn team_snapshot(node: &Node, org: &Id, team: &Id) -> Result<TeamSnapshot> {
    let (doc, person) = membership(node, org)?;
    let place = doc
        .body
        .team(team)
        .ok_or_else(|| Error::not_found("not found"))?;
    if let Some(hosted) = node.hosted(org, &place.id) {
        let view = runtime_view(node, &hosted).await?;
        let reader = Reader::Hosted {
            hosted: &hosted,
            person: &person.id,
            definition: &doc.body,
        };
        let viewer = viewer_name(&hosted, &person.id);
        let mine = mine(&view, &reader);
        let person_parties = crate::views::person_parties(&doc.body, &hosted);
        let join = crate::views::join_agents(
            &doc.body,
            &place.id,
            &view.people,
            &crate::views::entries_of(&hosted),
            &person_parties,
        );
        return Ok(TeamSnapshot {
            relayed_for: relayed_for(&doc.body, &hosted, &view, &mine),
            mine,
            waiting_on_viewer: waiting_on_viewer(&view, viewer.as_deref()),
            agent_parties: join.parties_with_absent(),
            person_parties: join.without_clashing(crate::views::unshared_persons(person_parties)),
            rule_requests: rule_request_ids(node, org, &place.id),
            held: BTreeMap::new(),
            changed: Vec::new(),
            in_talk: BTreeMap::new(),
            view: crate::views::with_absent(view, join.absent),
            viewer,
            source: SnapshotSource::Local,
        });
    }
    let replica = node.store().load_replica(org, team)?.unwrap_or_default();
    let Replica {
        fetched_at,
        tried_at,
        error,
        error_code,
        view,
        viewer,
        answers_for,
        agent_parties,
        person_parties,
        is_not_found,
        ..
    } = replica;
    let Some(view) = view else {
        let why = error.unwrap_or_else(|| "not read yet".to_owned());
        // The team's node answered that it runs no such team: an answer, which reading again does not change, so not a
        // 503 that a client takes as "try again in a moment".
        if is_not_found {
            return Err(Error::not_found(format!(
                "{org}/{team} is not running on the node the org names for it: {why}"
            )));
        }
        return Err(Error::new(
            ErrorKind::Unavailable,
            format!("no replica of {org}/{team} yet: {why}"),
        ));
    };
    let tried_at = timestamp(Some(&tried_at))
        .ok_or_else(|| Error::internal("the replica's time is malformed"))?;
    // A team whose node answered 404 offers nothing to answer: `Reader::Unserved` is nobody's request and nobody's wait.
    let reader = Reader::remote(viewer.as_deref(), &answers_for, is_not_found);
    let mine = mine(&view, &reader);
    let source = SnapshotSource::Replica {
        fetched_at: timestamp(fetched_at.as_deref()),
        tried_at,
        error,
        error_code,
    };
    let person_parties = crate::views::known_person_parties(&doc.body, team, &person_parties);
    let join = crate::views::join_agents(
        &doc.body,
        team,
        &view.people,
        &agent_parties,
        &person_parties,
    );
    let relayed_for = remote_relayed_for(&doc.body, &answers_for, &node.account(), &view, &mine);
    let waiting_on_viewer = waiting_on_viewer(&view, reader.viewer_name());
    Ok(TeamSnapshot {
        relayed_for,
        waiting_on_viewer,
        // Never on the team node's word: only the parties this node's definition places in the team's reach, joined
        // by this node's own reading of the participants.
        agent_parties: join.parties_with_absent(),
        person_parties: join.without_clashing(crate::views::unshared_persons(person_parties)),
        // Never from the team's node: a replica has no place for it, so a node's rule requests never cross nodes.
        rule_requests: Vec::new(),
        held: BTreeMap::new(),
        changed: Vec::new(),
        in_talk: BTreeMap::new(),
        mine,
        view: crate::views::with_absent(view, join.absent),
        viewer,
        source,
    })
}

/// The ids of the requests this node filed for broken rules in `team`, by its record; none when the record cannot be
/// read (`agency status` says so), and a client then shows them as any request.
fn rule_request_ids(node: &Node, org: &Id, team: &Id) -> Vec<String> {
    node.store()
        .rule_breakings()
        .map(|record| {
            record
                .requests
                .into_iter()
                .filter(|one| &one.rule.org == org && &one.rule.unit == team)
                .map(|one| one.id)
                .collect()
        })
        .unwrap_or_default()
}

/// For each of the reader's requests that is addressed to a seat or an external party: whom it is for.
pub(crate) fn relayed_for(
    definition: &OrgDefinition,
    hosted: &HostedTeam,
    view: &TeamView,
    mine: &[String],
) -> BTreeMap<String, String> {
    let requests = view.requests.iter().filter(|one| mine.contains(&one.id));
    requests
        .filter_map(|request| {
            let (_, label) = addressed_party(definition, hosted, request.to.as_deref())?;
            Some((request.id.clone(), label.to_owned()))
        })
        .collect()
}

/// `relayed_for` for a team on another node: the seats and external parties its node says the reader
/// answers for, with their labels from this node's definition of the org.
pub(crate) fn remote_relayed_for(
    definition: &OrgDefinition,
    answers_for: &[AnswersFor],
    reader: &Id,
    view: &TeamView,
    mine: &[String],
) -> BTreeMap<String, String> {
    let requests = view.requests.iter().filter(|one| mine.contains(&one.id));
    requests
        .filter_map(|request| {
            let (_, label) =
                remote_addressed_party(definition, answers_for, reader, request.to.as_deref())?;
            Some((request.id.clone(), label.to_owned()))
        })
        .collect()
}

/// A note's text, trimmed; empty is none. At most `MAX_NOTE` characters.
fn note_text(raw: Option<String>, field: &str) -> Result<Option<String>> {
    let text = raw
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty());
    if text
        .as_ref()
        .is_some_and(|text| text.chars().count() > MAX_NOTE)
    {
        return Err(Error::bad_request(format!(
            "{field} is at most {MAX_NOTE} characters"
        )));
    }
    Ok(text)
}

/// Keeps a decision signed by one of the account's devices and answers at once; the node applies or sends it
/// in the background (see `kept`). The same envelope sent again gets the answer for where it is now.
pub fn submit_signed_decision(
    node: &Node,
    caller: &Caller,
    org: &Id,
    team: &Id,
    input: SignedDecisionInput,
) -> Result<DecisionResult> {
    let (doc, _) = membership_of(node, caller, org)?;
    // A guest decides only in a team on this node that addresses it, as it reads only those.
    if let Caller::Guest(guest) = caller {
        if !crate::guest_reads::addresses(node, &doc.body, team, &guest.member) {
            return Err(Error::not_found("not found"));
        }
    }
    let note = DecisionNote {
        title: note_text(input.title, "title")?,
        choice_label: note_text(input.choice_label, "choiceLabel")?,
    };
    if note.choice_label.is_some() && input.envelope.body.payload.choice.is_none() {
        return Err(Error::bad_request("choiceLabel needs a choice"));
    }
    let account = caller.account(node);
    let (kind, target) = (input.envelope.body.kind, input.envelope.body.target.clone());
    let result = result_of(keep_signed(
        node,
        &account,
        org,
        team,
        input.envelope,
        note,
    )?)?;
    crate::holds::answered(node, caller, org, team, kind, &target);
    Ok(result)
}

/// A refusal by the team's node or runtime is a conflict: the client should re-read the team, because the
/// request has most likely been answered or closed.
fn result_of(kept: Kept) -> Result<DecisionResult> {
    let (outcome, message) = match kept {
        Kept::Applied => (DecisionOutcome::Applied, None),
        Kept::Delivered => (DecisionOutcome::Delivered, None),
        Kept::Queued(why) => (DecisionOutcome::Queued, why),
        Kept::Refused(why) => {
            return Err(Error {
                code: why.code,
                ..Error::new(
                    ErrorKind::Conflict,
                    format!("the team's node refused: {}", why.message),
                )
            })
        }
    };
    Ok(DecisionResult { outcome, message })
}

/// Where a logged decision is now: waiting in the outbox, refused, or (once nothing waits for it)
/// applied to a team on this node or delivered to the team's node.
fn state_of(
    record: &DecisionRecord,
    decided_at: &Timestamp,
    pending: &[Parcel],
    refused: &[Parcel],
    waits_on: impl FnOnce(&Parcel) -> Option<WaitsOn>,
) -> DecisionState {
    let id = record.id.as_str();
    if let Some(parcel) = pending.iter().find(|parcel| parcel.id == id) {
        let next_at = timestamp(Some(&parcel.next_at)).unwrap_or_else(|| decided_at.clone());
        return DecisionState::Queued {
            attempts: parcel.attempts,
            next_at,
            last_error: parcel.last_error.clone(),
            waits_on: waits_on(parcel),
        };
    }
    match refused.iter().find(|parcel| parcel.id == id) {
        Some(parcel) => DecisionState::Refused {
            message: parcel.last_error.clone().unwrap_or_default(),
            code: parcel.last_code.clone(),
        },
        None if record.is_local => DecisionState::Applied,
        None => DecisionState::Delivered,
    }
}

/// Default and largest number of entries `decision_log` returns.
pub const DEFAULT_LOG_LIMIT: usize = 50;
pub const MAX_LOG_LIMIT: usize = 200;

/// The account's recent decisions in orgs it still belongs to, newest first, with where each one went.
pub fn decision_log(node: &Node, limit: Option<usize>) -> Result<DecisionLog> {
    decision_log_of(node, &Caller::Owner, limit)
}

/// The caller's own recent decisions: the owner's, or a guest's, never one another's.
pub fn decision_log_of(node: &Node, caller: &Caller, limit: Option<usize>) -> Result<DecisionLog> {
    let limit = limit.unwrap_or(DEFAULT_LOG_LIMIT).clamp(1, MAX_LOG_LIMIT);
    let (pending, refused) = (
        node.store().pending_parcels()?,
        node.store().refused_parcels()?,
    );
    // Read deep enough that the caller's own decisions fill the limit when others' are among them.
    let visible = node
        .store()
        .recent_decisions(MAX_LOG_LIMIT)?
        .into_iter()
        .filter(|record| record.is_by(&caller.account(node), &node.account()))
        .filter(|record| membership_of(node, caller, &record.org).is_ok())
        .take(limit);
    Ok(DecisionLog {
        entries: visible
            .filter_map(|record| entry_of(node, caller, record, &pending, &refused))
            .collect(),
    })
}

/// One logged decision of the account, with where it is now. Not found for an id the log does not hold
/// (it keeps the last 500), and for a decision in an org the account no longer belongs to.
pub fn decision_entry(node: &Node, id: &str) -> Result<DecisionEntry> {
    decision_entry_of(node, &Caller::Owner, id)
}

/// One logged decision of the caller (the owner's, or a guest's, never one another's), with the request it answered
/// as the node read it then.
pub fn decision_entry_of(node: &Node, caller: &Caller, id: &str) -> Result<DecisionEntry> {
    let (pending, refused) = (
        node.store().pending_parcels()?,
        node.store().refused_parcels()?,
    );
    node.store()
        .recent_decisions(usize::MAX)?
        .into_iter()
        .find(|record| {
            record.id.as_str() == id
                && record.is_by(&caller.account(node), &node.account())
                && membership_of(node, caller, &record.org).is_ok()
        })
        .and_then(|record| {
            let request = record.request.clone();
            entry_of(node, caller, record, &pending, &refused)
                .map(|entry| DecisionEntry { request, ..entry })
        })
        .ok_or_else(|| Error::not_found("not found"))
}

fn entry_of(
    node: &Node,
    caller: &Caller,
    record: DecisionRecord,
    pending: &[Parcel],
    refused: &[Parcel],
) -> Option<DecisionEntry> {
    let decided_at = timestamp(Some(&record.at))?;
    let state = state_of(&record, &decided_at, pending, refused, |parcel| {
        let team_node = waits_on::team_node(node, &record.org, &record.team);
        waits_on::of_decision(&team_node, parcel, caller, node.now())
    });
    Some(DecisionEntry {
        id: record.id.as_str().to_owned(),
        org: record.org,
        team: record.team,
        kind: record.kind,
        target: record.target,
        title: record.title,
        text: record.payload.text,
        choice: record.payload.choice,
        choice_label: record.choice_label,
        relayed_for: record.relayed_for,
        signer: record.signer,
        decided_at,
        state,
        request: None,
    })
}

/// The other home nodes the owner configured (`homeNodes`), each with a label of 1 to 80 characters and
/// a usable origin that is not this node's own; and a line for each entry left out, for the node's log.
pub fn home_nodes(config: &NodeConfig) -> (Vec<HomeNode>, Vec<String>) {
    let mut kept: Vec<HomeNode> = vec![];
    let mut left_out = vec![];
    let own = home_node_origin(&config.url);
    for entry in &config.home_nodes {
        let label = entry.label.trim();
        let url = home_node_origin(&entry.url);
        let reason = match &url {
            _ if !(1..=80).contains(&label.chars().count()) => {
                Some("its label must be 1 to 80 characters")
            }
            None => Some(
                "its url must be https://<host>[:<port>], or http:// on this machine, with no path",
            ),
            Some(url) if Some(url) == own.as_ref() => Some("it is this node"),
            Some(url) if kept.iter().any(|one| &one.url == url) => Some("it is listed twice"),
            Some(_) => None,
        };
        match (reason, url) {
            (None, Some(url)) => kept.push(HomeNode {
                label: label.to_owned(),
                url,
            }),
            (reason, _) => left_out.push(format!(
                "home node {:?} ({}) is left out: {}",
                entry.label,
                entry.url,
                reason.unwrap_or("its url is not usable")
            )),
        }
    }
    (kept, left_out)
}
