//! A team's delivery evaluation (docs/protocol.md, "Evaluation"): worked out on the node the team runs on
//! from its repositories on GitHub and its token usage, and passed on to other nodes over a signed read.
//! Nothing is stored here; a read of GitHub is kept for a short while by the adapter, not by this module.
use crate::client::membership;
use crate::config::HostedTeam;
use crate::delivery::{attribute, evaluate, of_team, without_team, Input, Period};
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::ports::{DeliveryError, PeerError};
use crate::read_auth::{sign_team_read, verify_team_read_once, ReadAuth};
use crate::routes;
use crate::unseen;
use crate::usage::check_days;
use agency_proto::evaluation::{
    Evaluation, MergedCounts, OrgWithoutTeam, TeamEvaluation, TeamUnavailable,
    WithoutTeamRepository,
};
use agency_proto::org::TeamPlace;
use agency_proto::participant_metrics::ParticipantMetrics;
use agency_proto::usage::DEFAULT_USAGE_DAYS;
use agency_proto::{clock, Date, Id, Role, Timestamp};
use std::collections::BTreeMap;

/// How long a read of the numbers of a team on this node waits for GitHub when nothing it read is kept: for the
/// owner's own screen, and for another node, which gives up after 8 seconds and says "did not answer". A read
/// that takes longer is not stopped: the team is listed as unavailable ("still being read") and the next
/// question finds what it read.
pub const OWNER_READ_WAIT: std::time::Duration = std::time::Duration::from_secs(20);
pub const PEER_READ_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

/// The answer for a team that has no numbers: it is listed as unavailable, with the reason.
fn unavailable(
    node: &Node,
    hosted: &HostedTeam,
    period: &Period,
    days: u32,
    reason: String,
) -> Evaluation {
    Evaluation {
        org: hosted.org.clone(),
        days,
        from: period.first(),
        until: period.last(),
        generated_at: generated_at(node),
        teams: vec![],
        unavailable: vec![TeamUnavailable {
            team: hosted.team.clone(),
            reason,
        }],
        without_team: None,
    }
}

fn generated_at(node: &Node) -> Timestamp {
    Timestamp::parse(&node.now_text()).expect("the node's time is RFC 3339")
}

/// The cost of each day's tokens, if the team's runtime reports usage. Without it the costs are zero:
/// delivery numbers do not wait for them.
async fn daily_costs(node: &Node, hosted: &HostedTeam, days: u32) -> Vec<(Date, f64)> {
    known_daily_costs(node, hosted, days)
        .await
        .unwrap_or_default()
}

/// The cost of each day's tokens when the team's runtime reports usage, and nothing when it does not: a
/// cost that is zero because it is unknown is not a cost of zero.
pub(crate) async fn known_daily_costs(
    node: &Node,
    hosted: &HostedTeam,
    days: u32,
) -> Option<Vec<(Date, f64)>> {
    let usage = node.runtime().token_usage(hosted, days).await.ok()?;
    Some(
        usage
            .by_day
            .into_iter()
            .map(|day| (day.date, day.cost_usd.values().sum()))
            .collect(),
    )
}

/// The team's participants over the period, if its runtime reports them and what it reports is what was
/// asked for (the team, the range, and the node's time zone, so that its days are the evaluation's days).
/// Without it the numbers are the same as before: they do not wait for participants.
async fn participants_of(
    node: &Node,
    hosted: &HostedTeam,
    days: u32,
    offset_minutes: i32,
) -> Option<ParticipantMetrics> {
    let report = node
        .runtime()
        .participant_metrics(hosted, days, offset_minutes)
        .await
        .ok()?;
    report
        .check(&hosted.org, &hosted.team, days, Some(offset_minutes))
        .ok()?;
    Some(report)
}

/// The evaluation of a team on this node over the last `days` days, as the answer of one team: the team
/// in `teams`, or in `unavailable` with the reason it has no numbers. It does not fail: a team that cannot
/// be evaluated is a result that a screen shows, not an error that blanks it. What each participant did
/// is the team owner's to read: it is worked out, and runs the team's runtime, only when `reader` (an org
/// member id) is the team's owner.
pub async fn evaluate_hosted(
    node: &Node,
    hosted: &HostedTeam,
    days: u32,
    reader: &Id,
    wait: std::time::Duration,
) -> Evaluation {
    let now = node.now();
    let period = Period::new(now, node.utc_offset(), days);
    let Some(source) = hosted.delivery_source() else {
        let reason = "no repositories are configured for this team".to_owned();
        return unavailable(node, hosted, &period, days, reason);
    };
    let facts = match node
        .delivery()
        .facts_within(&source, period.start(), wait)
        .await
    {
        Ok(facts) => facts,
        Err(DeliveryError(reason)) => return unavailable(node, hosted, &period, days, reason),
    };
    let without_team = without_team(hosted.delivery.as_ref(), &facts.pull_requests, &period);
    let pull_requests = of_team(hosted.delivery.as_ref(), facts.pull_requests);
    let costs = daily_costs(node, hosted, days).await;
    let offset_minutes = i32::from(node.utc_offset().whole_minutes());
    let participants = match reader == &hosted.owner {
        true => participants_of(node, hosted, days, offset_minutes).await,
        false => None,
    };
    let input = Input {
        now,
        offset: node.utc_offset(),
        days,
        pull_requests: &pull_requests,
        runs: &facts.runs,
        cost_by_day: &costs,
    };
    let mut team = evaluate(hosted.team.clone(), &input);
    team.without_team = without_team;
    // The time the numbers were read is the node's own time less their age, so that it is never after the
    // answer made at the same node's time.
    team.read_at = facts
        .age
        .and_then(|age| clock::Duration::try_from(age).ok())
        .and_then(|age| Timestamp::parse(&clock::format(now - age)).ok());
    if let Some(report) = &participants {
        (team.participants, team.unattributed_merged) = attribute(report, &pull_requests, &period);
    }
    // The org's part of an answer lists what its teams list, so that the answer is well formed whoever reads it:
    // for one team, that team's own pull requests without a team.
    let without_team = org_without_team(std::slice::from_ref(&team));
    Evaluation {
        org: hosted.org.clone(),
        days,
        from: period.first(),
        until: period.last(),
        generated_at: generated_at(node),
        teams: vec![team],
        unavailable: vec![],
        without_team,
    }
}

/// The evaluation of a team on another node, read live from it. Whatever goes wrong becomes the reason
/// the team is unavailable: no address and nothing the other node said is passed on.
async fn remote_evaluation(
    node: &Node,
    org: &Id,
    place: &TeamPlace,
    days: u32,
) -> std::result::Result<Evaluation, String> {
    let path = routes::evaluation(org, &place.id, days);
    let auth = sign_team_read(node, org, place, &path).map_err(|error| error.message)?;
    let mut answer = node
        .peers()
        .get_evaluation(&place.node, &path, &auth)
        .await
        .map_err(|error| match error {
            PeerError::Status { status: 404, .. } => {
                "the team's node does not give delivery numbers".to_owned()
            }
            PeerError::Status { status: 403, .. } => {
                "the team's node does not give delivery numbers to this account".to_owned()
            }
            _ => "the team's node did not answer".to_owned(),
        })?;
    // The org's part of what a node answers for one team is worked out here from the team's own lists, as the
    // org's answer does for every team, and not taken from the node: a node that does not give it (one of an
    // earlier release left it out) is still read, and the lists it gives are still checked.
    answer.without_team = org_without_team(&answer.teams);
    let names_the_team = |teams: &[Id]| teams.len() == 1 && teams[0] == place.id;
    let named: Vec<Id> = answer
        .teams
        .iter()
        .map(|team| team.team.clone())
        .chain(answer.unavailable.iter().map(|team| team.team.clone()))
        .collect();
    if answer.check(org, days).is_err() || !names_the_team(&named) {
        return Err("the team's node sent an answer that is not what was asked for".to_owned());
    }
    Ok(answer)
}

/// The evaluation of every team of an org for the node's account (Client API): a team on this node is
/// worked out here and a team elsewhere is read from its node. A team that cannot answer is listed in
/// `unavailable` with the reason, and the others are still answered. `days` defaults to 14. An answerer
/// of the org does not read it, as it does not read token usage on a team's node.
pub async fn org_evaluation(node: &Node, org: &Id, days: Option<u32>) -> Result<Evaluation> {
    let (doc, person) = membership(node, org)?;
    if person.role == Role::Answerer {
        return Err(Error::new(
            ErrorKind::Forbidden,
            "an answerer does not read the org's evaluation",
        ));
    }
    let days = check_days(days.unwrap_or(DEFAULT_USAGE_DAYS))?;
    let period = Period::new(node.now(), node.utc_offset(), days);
    let mut answer = Evaluation {
        org: org.clone(),
        days,
        from: period.first(),
        until: period.last(),
        generated_at: generated_at(node),
        teams: vec![],
        unavailable: vec![],
        without_team: None,
    };
    // The teams are read together, so that one that waits for GitHub does not hold back the others: each is
    // bounded by its own wait, and the answer is in the order of the definition.
    let places: Vec<TeamPlace> = doc.body.teams().collect();
    let reads = places.iter().map(|place| async {
        match node.hosted(org, &place.id) {
            Some(hosted) => {
                Ok(evaluate_hosted(node, &hosted, days, &person.id, OWNER_READ_WAIT).await)
            }
            None => remote_evaluation(node, org, place, days).await,
        }
    });
    let answers = futures_util::future::join_all(reads).await;
    for (place, one) in places.iter().zip(answers) {
        match one {
            Ok(one) => {
                answer.teams.extend(one.teams);
                answer.unavailable.extend(one.unavailable);
            }
            Err(reason) => answer.unavailable.push(TeamUnavailable {
                team: place.id.clone(),
                reason,
            }),
        }
    }
    answer.without_team = org_without_team(&answer.teams);
    Ok(answer)
}

/// The org's pull requests without a team, each once: for every repository the teams list, the list of the first
/// team (in the order of `teams`, the definition's) that lists it. Two teams that share a repository read the
/// same pull requests, so the second list would count them again; their periods can differ by their nodes' time
/// zones, and the count then follows the first team's period. A repository's name ignores case: two teams that
/// spell it differently read the same pull requests, so they are one repository, named as the first team spells
/// it. `None` when no team lists any.
fn org_without_team(teams: &[TeamEvaluation]) -> Option<OrgWithoutTeam> {
    let mut by_repository: BTreeMap<String, &WithoutTeamRepository> = BTreeMap::new();
    for team in teams {
        for one in &team.without_team {
            by_repository
                .entry(one.repo.to_ascii_lowercase())
                .or_insert(one);
        }
    }
    if by_repository.is_empty() {
        return None;
    }
    let (mut merged, mut reverts) = (MergedCounts::default(), 0);
    for one in by_repository.values() {
        merged.add(&one.merged);
        reverts += one.reverts;
    }
    Some(OrgWithoutTeam {
        merged,
        reverts,
        by_repository: by_repository.into_values().cloned().collect(),
    })
}

/// The evaluation of a team on this node, for a signed read by a member of its org. The signature must
/// cover the path with this `days`. An answerer does not read it, as it does not read token usage.
pub async fn hosted_evaluation(
    node: &Node,
    org: &Id,
    team: &Id,
    days: u32,
    auth: &ReadAuth,
) -> Result<Evaluation> {
    let hosted = node.hosted(org, team);
    let doc = node.store().load_org(org)?;
    let reader = verify_team_read_once(
        node,
        doc.as_ref().map(|doc| &doc.body),
        hosted.is_some(),
        auth,
        "GET",
        &routes::evaluation(org, team, days),
    )?;
    let hosted =
        hosted.ok_or_else(|| unseen::refused("a read of a team that does not run here"))?;
    if reader.role == Role::Answerer {
        return Err(Error::new(
            ErrorKind::Forbidden,
            "an answerer does not read the team's evaluation",
        ));
    }
    Ok(evaluate_hosted(node, &hosted, check_days(days)?, &reader.id, PEER_READ_WAIT).await)
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_proto::clock;

    fn team(name: &str, lists: &[(&str, u32)]) -> TeamEvaluation {
        let day = Date::parse("2026-11-24").unwrap();
        let evaluation = crate::delivery::evaluate(
            Id::parse(name).unwrap(),
            &crate::delivery::Input {
                now: clock::parse("2026-11-24T12:00:00Z").unwrap(),
                offset: agency_proto::clock::UtcOffset::UTC,
                days: 1,
                pull_requests: &[],
                runs: &[],
                cost_by_day: &[],
            },
        );
        let _ = day;
        TeamEvaluation {
            without_team: lists
                .iter()
                .map(|(repo, fixes)| WithoutTeamRepository {
                    repo: (*repo).to_owned(),
                    merged: MergedCounts {
                        fix: *fixes,
                        ..MergedCounts::default()
                    },
                    reverts: 0,
                })
                .collect(),
            ..evaluation
        }
    }

    fn fixes(org: &OrgWithoutTeam, repo: &str) -> u32 {
        org.by_repository
            .iter()
            .find(|one| one.repo == repo)
            .unwrap()
            .merged
            .fix
    }

    #[test]
    fn two_teams_that_list_a_repository_differently_give_the_first_teams_list_in_the_definitions_order(
    ) {
        let first = team("app", &[("acme/app", 2), ("acme/web", 1)]);
        let second = team("web", &[("acme/app", 5), ("acme/tools", 4)]);
        let org = org_without_team(&[first.clone(), second.clone()]).unwrap();
        assert_eq!(
            fixes(&org, "acme/app"),
            2,
            "the first team's, not the larger"
        );
        assert_eq!(fixes(&org, "acme/web"), 1);
        assert_eq!(
            fixes(&org, "acme/tools"),
            4,
            "a repository only the second lists"
        );
        assert_eq!(org.merged.fix, 7, "each repository once");
        // The other way round, the other list wins: it is the order, not the size.
        let org = org_without_team(&[second, first]).unwrap();
        assert_eq!(fixes(&org, "acme/app"), 5);
        assert_eq!(org.merged.fix, 10);
    }

    #[test]
    fn two_spellings_of_a_repository_are_one_and_named_as_the_first_team_writes_it() {
        let first = team("app", &[("acme/App", 2)]);
        let second = team("web", &[("acme/app", 5), ("acme/zoo", 1)]);
        let org = org_without_team(&[first, second]).unwrap();
        let names: Vec<&str> = org
            .by_repository
            .iter()
            .map(|one| one.repo.as_str())
            .collect();
        assert_eq!(
            names,
            ["acme/App", "acme/zoo"],
            "one row for the two spellings, as the first writes it"
        );
        assert_eq!(fixes(&org, "acme/App"), 2, "the first team's, counted once");
        assert_eq!(org.merged.fix, 3, "not 2 + 5 + 1");
    }

    #[test]
    fn no_team_that_lists_a_repository_leaves_the_part_out() {
        assert_eq!(
            org_without_team(&[team("app", &[]), team("web", &[])]),
            None
        );
    }
}
