//! Giving a reader the timelines of a team's agents (docs/protocol.md, "Timeline", "Who reads it"): of a team on
//! this node from what the node keeps, of a team elsewhere from that team's node. A reader is given only the names
//! that are agents in the team's view at the time of the read, and that the team's `people` do not map to a member.
use super::link::step_requests;
use super::state::{millis, stamp};
use super::TimelineRecord;
use crate::agent_keys::may_act_as;
use crate::client::membership;
use crate::config::HostedTeam;
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::peer_about::note_not_found;
use crate::peer_features::refusal_for_lacking;
use crate::ports::PeerError;
use crate::read_auth::{sign_team_read, verify_team_read_once, ReadAuth};
use crate::{routes, unseen};
use agency_proto::about::Capability;
use agency_proto::clock::{Duration, OffsetDateTime};
use agency_proto::org::TeamPlace;
use agency_proto::timeline::{AgentTimeline, Timelines};
use agency_proto::view::{PersonKind, Request, TeamView};
use agency_proto::{Id, OrgDefinition, Role};
use std::collections::BTreeSet;

fn check_reader(role: Role) -> Result<()> {
    if role == Role::Answerer {
        return Err(Error::new(
            ErrorKind::Forbidden,
            "an answerer does not read the agents' timelines",
        ));
    }
    Ok(())
}

/// A team's timelines for the node's account (Client API). An answerer reads none of them, like the team's activity.
pub async fn team_timelines(node: &Node, org: &Id, team: &Id) -> Result<Timelines> {
    let (doc, person) = membership(node, org)?;
    let place = doc
        .body
        .team(team)
        .ok_or_else(|| Error::not_found("not found"))?;
    check_reader(person.role)?;
    match node.hosted(org, &place.id) {
        Some(hosted) => kept_timelines(node, &hosted).await,
        None => remote_timelines(node, org, &place).await,
    }
}

/// The timelines of a team on this node, for a signed read by a member of its org.
pub async fn hosted_timelines(
    node: &Node,
    org: &Id,
    team: &Id,
    auth: &ReadAuth,
) -> Result<Timelines> {
    let hosted = node.hosted(org, team);
    let doc = unseen::stored_definition(node, org);
    let reader = verify_team_read_once(
        node,
        doc.as_ref().map(|doc| &doc.body),
        hosted.is_some(),
        auth,
        "GET",
        &routes::timelines(org, team),
    )?;
    let hosted =
        hosted.ok_or_else(|| unseen::refused("a read of a team that does not run here"))?;
    check_reader(reader.role)?;
    kept_timelines(node, &hosted).await
}

/// The names a reader may be given: every one the view shows as an agent and as nothing else, and that `people` do
/// not map to anything but an agent of the org (`may_act_as`).
fn agents_of<'a>(
    view: &'a TeamView,
    definition: Option<&OrgDefinition>,
    hosted: &HostedTeam,
) -> BTreeSet<&'a str> {
    let others: BTreeSet<&str> = view
        .people
        .iter()
        .filter(|one| one.kind != PersonKind::Agent)
        .map(|one| one.id.as_str())
        .collect();
    view.people
        .iter()
        .map(|one| one.id.as_str())
        .filter(|name| !others.contains(name) && may_act_as(definition, hosted, name))
        .collect()
}

/// How far back an answer reaches, the longest first: a day, and shorter while the answer is longer than a
/// reader's node takes (`Timelines::fits`). At the last, only what has not ended is given.
const REACHES: [Duration; 6] = [
    Duration::hours(24),
    Duration::hours(12),
    Duration::hours(6),
    Duration::hours(3),
    Duration::hours(1),
    Duration::ZERO,
];

/// The record of each of `names` that has one, `None` standing for a record that cannot be read: said to be so, and
/// not an agent with no plan.
fn records_of<'a>(
    node: &Node,
    hosted: &HostedTeam,
    names: BTreeSet<&'a str>,
) -> Vec<(&'a str, Option<TimelineRecord>)> {
    let (org, team) = (&hosted.org, &hosted.team);
    names
        .into_iter()
        .filter_map(|name| match node.store().timeline(org, team, name) {
            Ok(record) => record.map(|record| (name, Some(record))),
            Err(_) => Some((name, None)),
        })
        .collect()
}

fn agent_since(
    name: &str,
    record: Option<&TimelineRecord>,
    requests: &[Request],
    now: OffsetDateTime,
    since: OffsetDateTime,
) -> Option<AgentTimeline> {
    let Some(record) = record else {
        return Some(AgentTimeline {
            name: name.into(),
            steps: Vec::new(),
            runs: Vec::new(),
            requests: Vec::new(),
            is_unreadable: true,
        });
    };
    let mut timeline = record.timeline_since(name, now, since);
    timeline.requests = step_requests(name, &timeline.steps, requests);
    let has_something = !timeline.steps.is_empty() || !timeline.runs.is_empty();
    has_something.then_some(timeline)
}

/// The answer that reaches the furthest back and that a reader's node takes.
fn fitted(
    hosted: &HostedTeam,
    records: &[(&str, Option<TimelineRecord>)],
    requests: &[Request],
    now: OffsetDateTime,
) -> Result<Timelines> {
    for reach in REACHES {
        let since = now - reach;
        let answer = Timelines {
            org: hosted.org.clone(),
            team: hosted.team.clone(),
            generated_at: stamp(millis(now)),
            since: stamp(millis(since)),
            agents: records
                .iter()
                .filter_map(|(name, record)| {
                    agent_since(name, record.as_ref(), requests, now, since)
                })
                .collect(),
        };
        if answer.fits() {
            return Ok(answer);
        }
    }
    Err(Error::new(
        ErrorKind::Unavailable,
        "what the team's agents have not finished is longer than an answer holds",
    ))
}

/// The timelines of a team on this node. Who is an agent is asked of its runtime at each read: while its view cannot
/// be read, nothing is given.
async fn kept_timelines(node: &Node, hosted: &HostedTeam) -> Result<Timelines> {
    let (org, team) = (&hosted.org, &hosted.team);
    let view = node.runtime().view(hosted).await.map_err(|_| {
        Error::new(
            ErrorKind::Unavailable,
            "the team runtime did not give the team's view, which says who its agents are",
        )
    })?;
    // `people` are read after the view has come: a name mapped to a member meanwhile is not given.
    let hosted = node
        .hosted(org, team)
        .ok_or_else(|| Error::not_found("not found"))?;
    let definition = node.store().load_org(org)?;
    let definition = definition.as_ref().map(|signed| &signed.body);
    let records = records_of(node, &hosted, agents_of(&view, definition, &hosted));
    fitted(&hosted, &records, &view.requests, node.now())
}

/// The timelines from the node a team runs on, read live. A node that cannot be reached, or whose answer is not
/// valid, is unavailable; one that does not give timelines is not found; one that refuses the reader (403) is passed
/// through.
async fn remote_timelines(node: &Node, org: &Id, place: &TeamPlace) -> Result<Timelines> {
    if let Some(reason) = refusal_for_lacking(
        node,
        org,
        &place.node,
        Capability::Timelines,
        "the agents' timelines",
    ) {
        return Err(Error::not_found(reason));
    }
    let path = routes::timelines(org, &place.id);
    let auth = sign_team_read(node, org, place, &path)?;
    let timelines = node
        .peers()
        .get_timelines(&place.node, &path, &auth)
        .await
        .map_err(|error| match error {
            PeerError::Status { status: 404, .. } => {
                let _ = note_not_found(node, org, &place.node);
                Error::not_found(error.to_string())
            }
            PeerError::Status { status: 403, .. } => Error::new(
                ErrorKind::Forbidden,
                "the team's node does not let this account read the agents' timelines",
            ),
            _ => Error::new(
                ErrorKind::Unavailable,
                format!("the team's node did not give the timelines: {error}"),
            ),
        })?;
    timelines.check(org, &place.id).map_err(|message| {
        Error::new(ErrorKind::Unavailable, format!("the team's node {message}"))
    })?;
    Ok(timelines)
}
