//! Reading the teams on other nodes: each replica, the org's definition from another of its nodes, and the wait
//! for a node that does not answer.
use super::served::check_view;
use super::Replica;
use crate::error::Result;
use crate::node::Node;
use crate::orgs;
use crate::peer_about;
use crate::ports::{DefinitionAccess, PeerError, Sign, ViewRead};
use crate::read_auth::{sign_for_peer, sign_team_read};
use crate::routes;
use crate::team_moves::is_same_origin;
use agency_proto::about::Capability;
use agency_proto::clock;
use agency_proto::org::{OrgDefinition, SignedOrg, TeamPlace};
use agency_proto::reason::ReasonCode;
use agency_proto::view::FederatedView;
use agency_proto::Id;

/// Why a team's view could not be read from its node, and whether that node answered 404 (the peer may not
/// be the release this node read it as).
struct FetchFailure {
    message: String,
    code: ReasonCode,
    is_not_found: bool,
    sign: Sign,
}

/// What a read of a team's view came to: the answer, checked, and the tag the node gave it; or that the answer this
/// node holds is still the one.
enum Fetched {
    Changed(Box<FederatedView>, Option<String>),
    Unchanged,
}

async fn fetch_view(
    node: &Node,
    org: &Id,
    place: &TeamPlace,
    have: Option<&str>,
) -> Result<Fetched, FetchFailure> {
    let path = routes::view(org, &place.id);
    let auth = sign_team_read(node, org, place, &path).map_err(|error| FetchFailure {
        message: error.message,
        code: ReasonCode::NotAsked,
        is_not_found: false,
        sign: Sign::Nothing,
    })?;
    let given = node.peers().get_view(&place.node, &path, &auth, have).await;
    node.heard().note(&place.node, &given, node.now());
    let read = given.map_err(|error| FetchFailure {
        is_not_found: matches!(error, PeerError::Status { status: 404, .. }),
        sign: error.sign(),
        code: error.code(),
        message: error.to_string(),
    })?;
    let other = |message: String| FetchFailure {
        message,
        code: ReasonCode::BadAnswer,
        is_not_found: false,
        sign: Sign::Answered,
    };
    let (fetched, tag) = match read {
        ViewRead::Unchanged if have.is_some() => return Ok(Fetched::Unchanged),
        ViewRead::Unchanged => {
            return Err(other(
                "answered that the view is unchanged to a read that held none".into(),
            ))
        }
        ViewRead::Answer { answer, tag } => (answer, tag),
    };
    fetched
        .check_answers_for()
        .and_then(|()| fetched.check_talk())
        .and_then(|()| fetched.check_agent_parties())
        .and_then(|()| fetched.check_person_parties())
        .map_err(|over| other(format!("sent an answer beyond the limits: {over}")))?;
    let (view, left_out) = check_view(fetched.view, org, &place.id).map_err(other)?;
    for line in node.left_out_said().new_lines(org, &place.id, &left_out) {
        node.journal().warn("explanation", &line);
    }
    Ok(Fetched::Changed(
        Box::new(FederatedView {
            view,
            viewer: fetched.viewer,
            answers_for: fetched.answers_for,
            may_message: fetched.may_message,
            takes_custody: fetched.takes_custody,
            agent_parties: fetched.agent_parties,
            person_parties: fetched.person_parties,
        }),
        tag,
    ))
}

async fn refresh_replica(node: &Node, org: &Id, place: &TeamPlace) -> Result<()> {
    // A replica that cannot be read is replaced by this read: it only keeps what the team's node answered, and the
    // answer is read again (what is lost is the count of failed tries).
    let previous = node
        .store()
        .load_replica(org, &place.id)
        .ok()
        .flatten()
        .unwrap_or_default();
    let now = node.now_text();
    // The tag is sent only for a view this node holds, to a node that lists `viewUnchanged`.
    let can_ask_unchanged = previous.view.is_some()
        && peer_about::lists(node, org, &place.node, Capability::ViewUnchanged)?;
    let have = previous.tag.as_deref().filter(|_| can_ask_unchanged);
    let read = fetch_view(node, org, place, have).await;
    let sign = read
        .as_ref()
        .map_or_else(|failure| failure.sign, |_| Sign::Answered);
    let last_read = previous.next_last_read(&place.node, sign, &now);
    let next = match read {
        Ok(Fetched::Changed(fetched, tag)) => Replica {
            fetched_at: Some(now.clone()),
            tried_at: now,
            error: None,
            error_code: None,
            view: Some(fetched.view),
            viewer: fetched.viewer,
            answers_for: fetched.answers_for,
            may_message: fetched.may_message,
            takes_custody: fetched.takes_custody,
            agent_parties: fetched.agent_parties,
            person_parties: fetched.person_parties,
            failures: 0,
            failing_since: None,
            last_read,
            is_not_found: false,
            tag,
            talk: previous.talk,
        },
        // The view this node holds is still the answer: nothing to keep but that it was read just now, and that the
        // team's node answered (which ends a wait).
        Ok(Fetched::Unchanged) => Replica {
            fetched_at: Some(now.clone()),
            tried_at: now,
            error: None,
            error_code: None,
            failures: 0,
            failing_since: None,
            last_read,
            is_not_found: false,
            ..previous
        },
        Err(failure) => {
            if failure.is_not_found {
                peer_about::note_not_found(node, org, &place.node)?;
            }
            Replica {
                failures: previous.failures.saturating_add(1),
                failing_since: previous.failing_since.clone().or_else(|| Some(now.clone())),
                tried_at: now,
                error: Some(failure.message),
                error_code: Some(failure.code),
                is_not_found: failure.is_not_found,
                last_read,
                ..previous
            }
        }
    };
    // Only after a read the team's node answered: what it gives of the talk goes with that view.
    let next = match next.failures {
        0 => crate::request_talk::refreshed(node, org, place, next).await,
        _ => next,
    };
    node.store().save_replica(org, &place.id, &next)
}

/// The most nodes one pass asks for a newer definition.
const MOST_DEFINITION_SOURCES: usize = 3;

/// The nodes to ask for a newer org definition, in the order to ask: one of the org's other nodes that runs a team,
/// preferring one whose team was last read without an error, so that a node that does not answer is not the one asked
/// every time; then the root's node this node joined through (agency#1077), which has the newest version a team node
/// may not have taken; then the other nodes of teams, in the definition's order. At most `MOST_DEFINITION_SOURCES`,
/// none of them this node. A team node that serves an old definition is thus no node that decides what this one learns.
fn definition_sources(node: &Node, doc: &SignedOrg) -> Vec<String> {
    let org = &doc.body.org;
    let elsewhere: Vec<TeamPlace> = doc
        .body
        .teams()
        .filter(|place| !node.runs_here(org, &place.id))
        .collect();
    let answered = |place: &&TeamPlace| {
        node.store()
            .load_replica(org, &place.id)
            .ok()
            .flatten()
            .is_some_and(|replica| replica.error.is_none() && replica.fetched_at.is_some())
    };
    let team_node = elsewhere
        .iter()
        .find(answered)
        .or_else(|| elsewhere.first())
        .map(|place| place.node.clone());
    let config = node.config();
    let root_node = config.root_node(org).map(str::to_owned);
    let others = elsewhere.iter().map(|place| place.node.clone());
    let mut sources: Vec<String> = vec![];
    for source in team_node.into_iter().chain(root_node).chain(others) {
        let is_known = sources.iter().any(|kept| is_same_origin(kept, &source));
        if !is_known && !is_same_origin(&source, &config.url) {
            sources.push(source);
        }
    }
    sources.truncate(MOST_DEFINITION_SOURCES);
    sources
}

/// Takes a newer org definition from the first of the nodes `definition_sources` names that has one, with the versions
/// in between. A node that has no newer version than this one is no end of the pass: the next is asked.
async fn refresh_definition(node: &Node, doc: &SignedOrg) -> Result<()> {
    let org = &doc.body.org;
    for source in definition_sources(node, doc) {
        let path = routes::definition(org);
        let access = DefinitionAccess::Signed(sign_for_peer(node, org, &source, &path)?);
        let Ok(newer) = node.peers().get_definition(&source, &path, &access).await else {
            continue;
        };
        if newer.body.version <= doc.body.version {
            continue;
        }
        if newer.body.version > doc.body.version + 1 {
            let _ = orgs::catch_up(node, &source, org, newer.body.version).await;
        }
        let _ = orgs::receive(node, newer).await;
        return Ok(());
    }
    Ok(())
}

/// What `agency status` says of the teams whose node is being waited for: one line each, with since when its reads
/// fail, how many failed, and when it is read next.
pub fn waiting_lines(node: &Node) -> Result<Vec<String>> {
    let account = node.account();
    let mut lines = vec![];
    for doc in node.store().read_orgs()? {
        if doc.body.member(&account).is_none() || !reads_teams(&doc.body, &account) {
            continue;
        }
        let org = &doc.body.org;
        for place in doc
            .body
            .teams()
            .filter(|place| !node.runs_here(org, &place.id))
        {
            let replica = match node.store().load_replica(org, &place.id) {
                Ok(Some(replica)) => replica,
                Ok(None) => continue,
                Err(error) => {
                    lines.push(format!("Team {org}/{}: {error}", place.id));
                    continue;
                }
            };
            let Some(next) = replica.next_read_at() else {
                continue;
            };
            lines.push(format!(
                "Team {org}/{} on {}: not answering since {} ({} tries); next try at {}",
                place.id,
                place.node,
                replica.failing_since.as_deref().unwrap_or("?"),
                replica.failures,
                clock::format(next)
            ));
        }
    }
    Ok(lines)
}

/// Whether this node reads the teams on other nodes in `definition`: not when its account only hosts teams. Such an
/// account is refused what a team holds (`read_auth::verify_team_read_once`), and no one reads those replicas on a
/// node that has no person at its screens. The definition, the versions and `about` are still read from the org's
/// other nodes.
pub(crate) fn reads_teams(definition: &OrgDefinition, account: &Id) -> bool {
    !definition
        .member(account)
        .is_some_and(|member| member.is_node())
}

/// How many teams on other nodes are read at once. A team node that does not answer holds one of these for its
/// timeout, not the whole pass.
pub const READS_AT_ONCE: usize = 8;

/// Re-reads the replicas of every team on other nodes in the orgs this node's account belongs to, at most
/// `READS_AT_ONCE` at a time, and, at the same time, org by org, what the org's other nodes say about themselves
/// and the org's definition. The first failure to keep what was read is returned once everything was tried.
pub async fn refresh(node: &Node) -> Result<()> {
    refresh_teams(node, Due::Only).await
}

/// `refresh`, reading every team now, those whose node is being waited for included (`agency sync`).
pub async fn refresh_now(node: &Node) -> Result<()> {
    refresh_teams(node, Due::All).await
}

/// Which teams on other nodes a pass reads.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Due {
    /// Those whose node answered last time, or whose wait after failing is over.
    Only,
    All,
}

/// Whether the team's replica should be read now: it is read when its node answered last time, when its wait after
/// failing is over, and when the team's node has answered this node in another way since the read that failed (an
/// outbox parcel it took or refused, its `about`: `Node::note_answer`).
fn is_due(node: &Node, org: &Id, place: &TeamPlace, due: Due) -> bool {
    if due == Due::All {
        return true;
    }
    // A replica that cannot be read is due: the read that follows replaces it.
    let Ok(Some(replica)) = node.store().load_replica(org, &place.id) else {
        return true;
    };
    let Some(next) = replica.next_read_at() else {
        return true;
    };
    let tried_at = clock::parse(&replica.tried_at);
    let has_answered_since = node
        .answered_at(&place.node)
        .zip(tried_at)
        .is_some_and(|(answered, tried)| answered > tried);
    next <= node.now() || has_answered_since
}

async fn refresh_teams(node: &Node, due: Due) -> Result<()> {
    use futures_util::stream::{self, StreamExt};
    let account = node.account();
    let orgs: Vec<SignedOrg> = node
        .store()
        .read_orgs()?
        .into_iter()
        .filter(|doc| doc.body.member(&account).is_some())
        .collect();
    let elsewhere: Vec<(Id, TeamPlace)> = orgs
        .iter()
        .filter(|doc| reads_teams(&doc.body, &account))
        .flat_map(|doc| {
            let org = &doc.body.org;
            doc.body
                .teams()
                .filter(|place| !node.runs_here(org, &place.id))
                .filter(|place| is_due(node, org, place, due))
                .map(|place| (org.clone(), place.clone()))
        })
        .collect();
    let org_ids: Vec<Id> = orgs.iter().map(|doc| doc.body.org.clone()).collect();
    let replicas = stream::iter(elsewhere)
        .map(|(org, place)| async move { refresh_replica(node, &org, &place).await })
        .buffer_unordered(READS_AT_ONCE)
        .collect::<Vec<Result<()>>>();
    let peers = stream::iter(orgs)
        .map(|doc| async move {
            let (about, definition) = futures_util::future::join(
                peer_about::refresh(node, &doc.body),
                refresh_definition(node, &doc),
            )
            .await;
            about.and(definition)
        })
        .buffer_unordered(READS_AT_ONCE)
        .collect::<Vec<Result<()>>>();
    let (replicas, peers) = futures_util::future::join(replicas, peers).await;
    // After the peers were read, so that what they said today is kept today.
    let noted = crate::releases::note(node, &org_ids);
    replicas.into_iter().chain(peers).chain([noted]).collect()
}
