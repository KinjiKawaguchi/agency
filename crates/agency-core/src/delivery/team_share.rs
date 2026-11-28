//! Telling the teams of a shared repository apart: a team that names a board field and an option counts
//! only the pull requests whose issue has that option (docs/protocol.md, "Evaluation").
use super::facts::MergedPullRequest;
use super::kinds::{classify, count, Kind};
use super::period::Period;
use crate::config::DeliveryConfig;
use agency_proto::evaluation::{MergedCounts, WithoutTeamRepository};
use std::collections::BTreeMap;

/// The option of the board field `field` on the issues `pull_request` closes: the first one the board lists.
/// The field's name and the option are compared without regard to case.
fn board_option<'a>(pull_request: &'a MergedPullRequest, field: &str) -> Option<&'a str> {
    pull_request
        .board
        .iter()
        .find(|one| one.field.trim().eq_ignore_ascii_case(field.trim()))
        .map(|one| one.value.as_str())
}

/// The pull requests that count for a team with this `delivery` setting: all of them when it names no team
/// field; otherwise those whose issue has the team's option. A pull request that closes no issue, or an issue
/// with no option in the field, counts for no team.
pub fn of_team(
    delivery: Option<&DeliveryConfig>,
    pull_requests: Vec<MergedPullRequest>,
) -> Vec<MergedPullRequest> {
    let Some((field, value)) = delivery.and_then(|delivery| {
        Some((
            delivery.team_field.as_deref()?,
            delivery.team_value.as_deref()?,
        ))
    }) else {
        return pull_requests;
    };
    pull_requests
        .into_iter()
        .filter(|one| {
            board_option(one, field)
                .is_some_and(|option| option.trim().eq_ignore_ascii_case(value.trim()))
        })
        .collect()
}

/// The pull requests that merged in the period and count for no team of a shared repository, by repository
/// name: those whose issue has no option at all in the team's board field (none when the team names no field).
/// One whose issue has another option is that team's, not counted here, since this node cannot know the other
/// teams and does not need to. The counts are a summary's: the types, and the reverts apart.
pub fn without_team(
    delivery: Option<&DeliveryConfig>,
    pull_requests: &[MergedPullRequest],
    period: &Period,
) -> Vec<WithoutTeamRepository> {
    let Some(field) = delivery.and_then(|delivery| delivery.team_field.as_deref()) else {
        return vec![];
    };
    // By name in order, where a name ignores case; each is written as the pull requests spell it.
    let mut found: BTreeMap<String, (&str, MergedCounts, u32)> = BTreeMap::new();
    for one in pull_requests {
        if !period.contains(one.merged_at) || board_option(one, field).is_some() {
            continue;
        }
        let (_, merged, reverts) = found.entry(one.repo.to_ascii_lowercase()).or_insert((
            one.repo.as_str(),
            MergedCounts::default(),
            0,
        ));
        match classify(&one.title, &one.body) {
            Kind::Revert => *reverts += 1,
            kind => count(merged, kind),
        }
    }
    found
        .into_values()
        .map(|(repo, merged, reverts)| WithoutTeamRepository {
            repo: repo.to_owned(),
            merged,
            reverts,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::delivery::BoardValue;
    use agency_proto::clock;

    fn pull_request(number: u64, board: &[(&str, &str)]) -> MergedPullRequest {
        let at = clock::parse("2026-11-24T09:00:00Z").unwrap();
        MergedPullRequest {
            repo: "acme/app".into(),
            number,
            title: "feat: x".into(),
            body: String::new(),
            opened_at: at,
            merged_at: at,
            first_commit_at: None,
            has_issue: !board.is_empty(),
            issue_started_at: None,
            closes_incident: false,
            work_type: None,
            board: board
                .iter()
                .map(|(field, value)| BoardValue {
                    field: (*field).into(),
                    value: (*value).into(),
                })
                .collect(),
        }
    }

    fn numbers(delivery: Option<&DeliveryConfig>, all: Vec<MergedPullRequest>) -> Vec<u64> {
        of_team(delivery, all)
            .iter()
            .map(|one| one.number)
            .collect()
    }

    fn keel() -> DeliveryConfig {
        DeliveryConfig {
            repos: vec!["acme/app".into()],
            host: None,
            team_field: Some("Team".into()),
            team_value: Some("Keel".into()),
        }
    }

    #[test]
    fn without_a_team_field_every_pull_request_counts() {
        let all = vec![pull_request(1, &[]), pull_request(2, &[("Team", "Web")])];
        let plain = DeliveryConfig {
            team_field: None,
            team_value: None,
            ..keel()
        };
        assert_eq!(numbers(Some(&plain), all.clone()), [1, 2]);
        assert_eq!(numbers(None, all), [1, 2]);
    }

    #[test]
    fn with_one_only_the_pull_requests_whose_issue_has_the_teams_option_count() {
        let all = vec![
            pull_request(1, &[("Team", "Keel")]),
            pull_request(2, &[("Team", "Web")]),
            pull_request(3, &[("Status", "Done")]),
            pull_request(4, &[]),
            pull_request(5, &[("Status", "Keel")]),
            pull_request(6, &[(" team ", " keel ")]),
        ];
        assert_eq!(numbers(Some(&keel()), all), [1, 6]);
    }

    #[test]
    fn the_first_option_the_board_lists_decides_when_an_issue_has_two() {
        let all = vec![
            pull_request(1, &[("Team", "Web"), ("Team", "Keel")]),
            pull_request(2, &[("Team", "Keel"), ("Team", "Web")]),
        ];
        assert_eq!(numbers(Some(&keel()), all), [2]);
    }

    fn titled(mut one: MergedPullRequest, repo: &str, title: &str) -> MergedPullRequest {
        one.repo = repo.into();
        one.title = title.into();
        one
    }

    fn period() -> Period {
        Period::new(
            clock::parse("2026-11-24T12:00:00Z").unwrap(),
            agency_proto::clock::UtcOffset::UTC,
            3,
        )
    }

    #[test]
    fn the_pull_requests_with_no_option_in_the_team_field_are_counted_for_no_team_by_repository_and_type(
    ) {
        let mut old = pull_request(9, &[]);
        old.merged_at = clock::parse("2026-11-01T09:00:00Z").unwrap();
        let all = vec![
            pull_request(1, &[("Team", "Keel")]),
            titled(
                pull_request(2, &[("Status", "Done")]),
                "acme/app",
                "feat: a",
            ),
            titled(pull_request(3, &[]), "acme/app", "fix: b"),
            titled(pull_request(4, &[]), "acme/app", "Revert \"fix: b\""),
            titled(pull_request(5, &[]), "acme/web", "docs: c"),
            pull_request(6, &[("Team", "Web")]),
            old,
        ];
        let found = without_team(Some(&keel()), &all, &period());
        let rows: Vec<(&str, u32, u32, u32, u32)> = found
            .iter()
            .map(|one| {
                (
                    one.repo.as_str(),
                    one.merged.feat,
                    one.merged.fix,
                    one.merged.docs,
                    one.reverts,
                )
            })
            .collect();
        assert_eq!(
            rows,
            [("acme/app", 1, 1, 0, 1), ("acme/web", 0, 0, 1, 0)],
            "by repository in order, the revert apart; another team's, this team's and one outside the period are not"
        );
    }

    #[test]
    fn a_team_that_names_no_field_has_none_without_a_team() {
        let all = vec![pull_request(1, &[]), pull_request(2, &[("Team", "Web")])];
        let plain = DeliveryConfig {
            team_field: None,
            team_value: None,
            ..keel()
        };
        assert!(without_team(Some(&plain), &all, &period()).is_empty());
        assert!(without_team(None, &all, &period()).is_empty());
    }

    #[test]
    fn the_team_the_without_a_team_and_the_other_teams_pull_requests_are_every_pull_request_once() {
        let all = vec![
            pull_request(1, &[("Team", "Keel")]),
            pull_request(2, &[("Team", "Web")]),
            pull_request(3, &[("Status", "Done")]),
            pull_request(4, &[]),
            pull_request(5, &[("Team", "keel")]),
        ];
        let own = of_team(Some(&keel()), all.clone()).len() as u32;
        let none: u32 = without_team(Some(&keel()), &all, &period())
            .iter()
            .map(|one| one.merged.total() + one.reverts)
            .sum();
        let others = all
            .iter()
            .filter(|one| {
                board_option(one, "Team").is_some_and(|option| !option.eq_ignore_ascii_case("Keel"))
            })
            .count() as u32;
        assert_eq!((own, none, others), (2, 2, 1));
        assert_eq!(
            own + none + others,
            all.len() as u32,
            "each pull request in one place"
        );
    }
}
