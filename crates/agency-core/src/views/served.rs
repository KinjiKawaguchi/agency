//! The TeamView of a team this node hosts: read from its runtime, checked, and served to a member or an answerer.
use super::addressing::{answerer_view, answers_for, viewer_name};
use crate::config::HostedTeam;
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::read_auth::{verify_team_read_once, ReadAuth};
use crate::unseen;
use agency_proto::view::{FederatedView, LeftOut};
use agency_proto::{Id, Role, TeamView};

/// A view is served or kept only if it is a view of the team that was asked for, within the limits of
/// a TeamView (`agency_proto::view::limits`). Both a runtime's view and another node's go through here. A request
/// whose explanation does not fit keeps the rest and loses the explanation (`TeamView::settled`): the requests
/// that were left out are answered, with why, for the caller to log.
pub fn check_view(view: TeamView, org: &Id, team: &Id) -> Result<(TeamView, Vec<LeftOut>), String> {
    if &view.org != org || &view.team != team {
        return Err(format!(
            "got a view of {}/{} instead of {org}/{team}",
            view.org, view.team
        ));
    }
    let (view, left_out) = view.settled();
    view.check_limits()
        .map_err(|over| format!("sent a view beyond the limits: {over}"))?;
    Ok((view, left_out))
}

/// The line of the node's log for an explanation that was left out of the view of a team.
pub fn left_out_line(org: &Id, team: &Id, left_out: &LeftOut) -> String {
    format!(
        "team {org}/{team}: the explanation of request {} was left out: {}",
        left_out.request, left_out.why
    )
}

/// The lines about left-out explanations that were said already, so that a request that stays bad is said once and not
/// on every read. Kept in memory: a restart says them again. It holds at most `SAID_AT_MOST` lines, and forgets them
/// all beyond that, so an agent that files many bad requests cannot make it grow without end.
#[derive(Default)]
pub struct LeftOutSaid(std::sync::Mutex<std::collections::HashSet<String>>);

const SAID_AT_MOST: usize = 1_000;

impl LeftOutSaid {
    /// The lines for what was left out of the view of `org`/`team` that have not been said before, each now said.
    pub fn new_lines(&self, org: &Id, team: &Id, left_out: &[LeftOut]) -> Vec<String> {
        let mut said = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut lines = Vec::new();
        for one in left_out {
            let line = left_out_line(org, team, one);
            if said.len() >= SAID_AT_MOST {
                said.clear();
            }
            if said.insert(line.clone()) {
                lines.push(line);
            }
        }
        lines
    }
}

/// The TeamView of a team this node hosts, read from its runtime, with each request's `via` from this node's record.
pub(crate) async fn runtime_view(node: &Node, hosted: &HostedTeam) -> Result<TeamView> {
    // The runtime is handed the definition with its view, so that its harness holds it before any message has passed.
    if let Some(definition) = node.store().load_org_shared(&hosted.org)? {
        crate::team_figures::offer(node, &definition.body, hosted);
        futures_util::future::join(
            crate::team_needs::offer(node, &definition.body, hosted),
            crate::team_elsewhere::offer(node, &definition.body, hosted),
        )
        .await;
        node.runtime().offer_definition(definition);
    }
    let began = node.now();
    let answer = node.runtime().view(hosted).await;
    node.last_views()
        .note(hosted, began, &answer, || node.now());
    let view = answer.map_err(|error| Error::new(ErrorKind::Unavailable, error.message))?;
    Ok(marked(node, view))
}

/// The view with the requests of both turns, for a reader that `runtime_view` has just been read for.
pub(crate) async fn runtime_view_with_team_turn(
    node: &Node,
    hosted: &HostedTeam,
) -> Result<TeamView> {
    let view = node
        .runtime()
        .view_with_team_turn(hosted)
        .await
        .map_err(|error| Error::new(ErrorKind::Unavailable, error.message))?;
    Ok(marked(node, view))
}

/// `view` with the requests that came with an agent key marked so, by this node's record.
fn marked(node: &Node, view: TeamView) -> TeamView {
    let asks = node.store().agent_asks().unwrap_or_else(|error| {
        node.journal().warn(
            "agent-keys",
            &format!("agent-asks.json could not be read, so no request says it came with a key ({error})"),
        );
        vec![]
    });
    crate::agent_keys::marked(view, &asks)
}

/// `runtime_view`, waiting at most `wait` for it: a runtime that does not answer by then is unavailable now, and the
/// read it was asked is left to finish without this one (the runtime adapter keeps its answer for the next read).
pub(crate) async fn runtime_view_within(
    node: &Node,
    hosted: &HostedTeam,
    wait: std::time::Duration,
) -> Result<TeamView> {
    use futures_util::future::{select, Either};
    match select(Box::pin(runtime_view(node, hosted)), node.sleep(wait)).await {
        Either::Left((view, _)) => view,
        Either::Right(_) => Err(Error::new(
            ErrorKind::Unavailable,
            format!(
                "the team's runtime did not answer within {} seconds",
                wait.as_secs()
            ),
        )),
    }
}

pub(crate) fn reads_full_view(role: Role) -> bool {
    match role {
        Role::Member => true,
        Role::Answerer => false,
    }
}

/// The TeamView of a team this node hosts, for a signed read by a member of its org, with the reader's
/// name in the team. `path` is the path the request was made to, which the signature covers.
pub async fn hosted_view(
    node: &Node,
    org: &Id,
    team: &Id,
    auth: &ReadAuth,
    path: &str,
) -> Result<FederatedView> {
    let hosted = node.hosted(org, team);
    let doc = crate::unseen::stored_definition(node, org);
    let definition = doc.as_deref().map(|doc| &doc.body);
    let reader = verify_team_read_once(node, definition, hosted.is_some(), auth, "GET", path)?;
    let hosted =
        hosted.ok_or_else(|| unseen::refused("a read of a team that does not run here"))?;
    let view = runtime_view(node, &hosted).await?;
    let view = match (reads_full_view(reader.role), definition) {
        (true, _) => view,
        (false, Some(definition)) => answerer_view(view, &hosted, &reader.id, definition),
        (false, None) => return Err(unseen::refused("a read in an org this node does not have")),
    };
    let answers_for = match definition {
        Some(definition) => answers_for(definition, &hosted, &reader.id),
        None => vec![],
    };
    let may_message = hosted.owner == reader.id;
    // A wrong `talk` setting takes none: messages to the team's agents are off, and the owner is told so.
    let takes_custody = match may_message {
        true => hosted.talk_custody(definition).unwrap_or_default(),
        false => vec![],
    };
    // A guest answerer's view is cut to what it answers: who the org's people are is not part of it.
    let person_parties = match (reads_full_view(reader.role), definition) {
        (true, Some(definition)) => super::parties::person_parties(definition, &hosted),
        _ => vec![],
    };
    // The join of the participants this answer carries; the reader joins them again by its own definition.
    let agent_parties = definition.map_or_else(Vec::new, |definition| {
        super::parties::join_agents(
            definition,
            &hosted.team,
            &view.people,
            &super::parties::entries_of(&hosted),
            &person_parties,
        )
        .parties
    });
    Ok(FederatedView {
        view,
        viewer: viewer_name(&hosted, &reader.id),
        answers_for,
        may_message,
        takes_custody,
        agent_parties,
        person_parties,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_proto::Timestamp;

    fn id(raw: &str) -> Id {
        Id::parse(raw).unwrap()
    }

    fn view(org: &str, team: &str) -> TeamView {
        let at = Timestamp::parse("2026-11-24T12:00:00Z").unwrap();
        TeamView {
            org: id(org),
            team: id(team),
            label: "App".into(),
            generated_at: at,
            people: vec![],
            requests: vec![],
            work: vec![],
            epics: vec![],
            needs_members: None,
        }
    }

    fn with_explained_request(context: &str) -> TeamView {
        let request: agency_proto::view::Request = serde_json::from_str(include_str!(
            "../../../../testdata/request-explanation.sample.json"
        ))
        .unwrap();
        let mut explained = view("acme", "app");
        explained.requests.push(agency_proto::view::Request {
            context: context.into(),
            ..request
        });
        explained
    }

    #[test]
    fn a_request_with_an_explanation_and_no_context_is_kept_with_the_text_of_the_explanation() {
        let (kept, left_out) =
            check_view(with_explained_request(""), &id("acme"), &id("app")).unwrap();
        assert_eq!(left_out, vec![]);
        let request = &kept.requests[0];
        let summary = &request.explanation.as_ref().unwrap().summary;
        assert!(
            request.context.starts_with(summary.as_str()),
            "{}",
            request.context
        );
        assert!(
            request.context.contains("holds the release"),
            "{}",
            request.context
        );
    }

    #[test]
    fn a_context_that_does_not_begin_with_the_summary_loses_the_explanation_and_not_the_view() {
        let (kept, left_out) = check_view(
            with_explained_request("Another text."),
            &id("acme"),
            &id("app"),
        )
        .unwrap();
        let request = &kept.requests[0];
        assert_eq!(request.explanation, None, "the explanation is left out");
        assert_eq!(
            request.context, "Another text.",
            "the context is as the team wrote it"
        );
        assert_eq!(left_out.len(), 1);
        assert_eq!(left_out[0].request, "r-20261124-113000-c3d4");
        assert!(left_out[0].why.contains("does not begin with the summary"));
        let line = left_out_line(&id("acme"), &id("app"), &left_out[0]);
        assert_eq!(
            line,
            format!(
                "team acme/app: the explanation of request r-20261124-113000-c3d4 was left out: {}",
                left_out[0].why
            )
        );
        assert!(
            !line.contains("Another text"),
            "the line holds nothing the team wrote"
        );
    }

    #[test]
    fn white_space_before_the_summary_or_the_context_does_not_matter() {
        let summary =
            "Decide whether a second frontend agent works on the web client for two weeks.";
        let (kept, left_out) = check_view(
            with_explained_request(&format!("\n  {summary} More.")),
            &id("acme"),
            &id("app"),
        )
        .unwrap();
        assert_eq!(left_out, vec![]);
        assert!(kept.requests[0].explanation.is_some());
    }

    #[test]
    fn a_left_out_explanation_is_said_once_for_as_long_as_the_reason_stays_and_the_memory_is_bounded(
    ) {
        let said = LeftOutSaid::default();
        let one = |request: &str, why: &str| LeftOut {
            request: request.into(),
            why: why.into(),
        };
        let (acme, app) = (id("acme"), id("app"));
        assert_eq!(said.new_lines(&acme, &app, &[one("r-1", "a")]).len(), 1);
        assert_eq!(
            said.new_lines(&acme, &app, &[one("r-1", "a")]),
            Vec::<String>::new()
        );
        assert_eq!(
            said.new_lines(&acme, &app, &[one("r-1", "b")]).len(),
            1,
            "another reason is another line"
        );
        assert_eq!(
            said.new_lines(&acme, &id("other"), &[one("r-1", "a")])
                .len(),
            1
        );
        for n in 0..SAID_AT_MOST {
            said.new_lines(&acme, &app, &[one(&format!("r-{n}"), "c")]);
        }
        assert_eq!(
            said.new_lines(&acme, &app, &[one("r-1", "a")]).len(),
            1,
            "beyond its bound it forgets, so it never grows without end"
        );
    }

    #[test]
    fn keeps_only_a_view_of_the_team_asked_for() {
        assert!(check_view(view("acme", "app"), &id("acme"), &id("app")).is_ok());
        assert!(check_view(view("acme", "app"), &id("acme"), &id("other")).is_err());
        assert!(check_view(view("acme", "app"), &id("other"), &id("app")).is_err());
    }
}
