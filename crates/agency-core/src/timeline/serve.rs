//! Giving a reader the timelines of a team's agents (docs/protocol.md, "Timeline", "Who reads it"): of a team on
//! this node from what the node keeps, of a team elsewhere from that team's node. A reader is given only the names
//! that are agents in the team's view, and that the team's `people` do not map to a member. The view is the one of the
//! time of the read, or, while the team's runtime does not answer, the one the node read last (`last_view`).
use super::last_view::agents_in;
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
use agency_proto::org::{SignedOrg, TeamPlace};
use agency_proto::timeline::{AgentTimeline, Timelines};
use agency_proto::view::Request;
use agency_proto::{Id, Role};
use futures_util::future::{select, Either};
use std::collections::BTreeSet;

/// How long the team's runtime is waited for before the timelines are given by the view read last, when there is one: a
/// reader on another node gives this node up after 8 seconds, while one run of the runtime's command may take 20.
const WAIT: std::time::Duration = std::time::Duration::from_secs(2);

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

/// The answer made at `now` that reaches the furthest back and that a reader's node takes. `view_at` is of which time
/// the view is when it was not read for this answer.
fn fitted(
    hosted: &HostedTeam,
    records: &[(&str, Option<TimelineRecord>)],
    requests: &[Request],
    now: OffsetDateTime,
    view_at: Option<OffsetDateTime>,
) -> Result<Timelines> {
    for reach in REACHES {
        let since = now - reach;
        let answer = Timelines {
            org: hosted.org.clone(),
            team: hosted.team.clone(),
            generated_at: stamp(millis(now)),
            since: stamp(millis(since)),
            view_at: view_at.map(|at| stamp(millis(at))),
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

fn no_view() -> Error {
    Error::new(
        ErrorKind::Unavailable,
        "the team runtime did not give the team's view, which says who its agents are",
    )
}

/// The timelines of a team on this node. Who is an agent is asked of its runtime at each read. While the runtime does
/// not answer, the view read last says it; with none that is recent enough, nothing is given, and nothing is given
/// either when the runtime answers something else than a view.
async fn kept_timelines(node: &Node, hosted: &HostedTeam) -> Result<Timelines> {
    let began = node.now();
    let answer = match select(node.runtime().view(hosted), node.sleep(WAIT)).await {
        Either::Left((answer, _)) => answer,
        Either::Right((_, read)) => match timelines_by_older_view(node, hosted)? {
            Some(timelines) => return Ok(timelines),
            None => read.await,
        },
    };
    node.last_views()
        .note(hosted, began, &answer, || node.now());
    let view = match answer {
        Ok(view) => view,
        Err(error) if error.is_unanswered() => {
            return timelines_by_older_view(node, hosted)?.ok_or_else(no_view)
        }
        Err(_) => return Err(no_view()),
    };
    // `people` are read after the view has come: a name mapped to a member meanwhile is not given.
    let (hosted, definition) = read_anew(node, hosted)?;
    let definition = definition.as_ref().map(|signed| &signed.body);
    let names = agents_in(&view)
        .into_iter()
        .filter(|name| may_act_as(definition, &hosted, name))
        .collect();
    let records = records_of(node, &hosted, names);
    fitted(&hosted, &records, &view.requests, node.now(), None)
}

/// The team as it is hosted now, and the definition this node holds of its org.
fn read_anew(node: &Node, hosted: &HostedTeam) -> Result<(HostedTeam, Option<SignedOrg>)> {
    let now = node
        .hosted(&hosted.org, &hosted.team)
        .ok_or_else(|| Error::not_found("not found"))?;
    Ok((now, node.store().load_org(&hosted.org)?))
}

/// The timelines by the team's view read last; none when there is none that is recent enough. The names are held to the
/// definition and the `people` of now. An agent of which the older view does not say whose steps are kept under its name
/// is given as one that cannot be read, and no request is named, since one that was open then may be answered by now.
fn timelines_by_older_view(node: &Node, hosted: &HostedTeam) -> Result<Option<Timelines>> {
    let (hosted, definition) = read_anew(node, hosted)?;
    let definition = definition.as_ref().map(|signed| &signed.body);
    let views = node.last_views();
    let Some(older) = views.older(&hosted, || node.now()) else {
        return Ok(None);
    };
    let records = records_of(node, &hosted, older.names(definition, &hosted));
    // Asked after the records are read: a session is noted before its changes are kept.
    let unsure = views.unsure_of(&older, &hosted, || node.now());
    let records: Vec<_> = records
        .into_iter()
        .map(|(name, record)| (name, record.filter(|_| !unsure.contains(name))))
        .collect();
    let timelines = fitted(&hosted, &records, &[], older.now, Some(older.at))?;
    if views.is_to_say(&hosted, || node.now()) {
        let at = timelines.view_at.as_ref().map_or("", |at| at.as_str());
        node.journal().warn(
            "timeline",
            &format!(
                "team {}/{}: its runtime does not answer, so its agents' timelines are given by its view of {at}",
                hosted.org, hosted.team
            ),
        );
    }
    Ok(Some(timelines))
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
