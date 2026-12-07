//! The evaluation of a team with several repositories: each one's own counts, lead times, and red time beside
//! the team's.
use super::*;

fn in_repo(mut one: MergedPullRequest, repo: &str) -> MergedPullRequest {
    one.repo = repo.into();
    one
}

fn run_in(repo: &str, commit: &str, finished: &str, verdict: Verdict) -> MainRun {
    MainRun {
        repo: repo.into(),
        ..run(commit, finished, verdict)
    }
}

/// Two repositories over three days (UTC): `acme/app` had a feature (2 h open) and a fix (1 h) on the 22nd and
/// main red from 10:00 to 12:00 on the 23rd; `acme/web` had a doc change (4 h), a feature (30 min), and a
/// revert (10 min), and main always green.
fn two_repositories() -> (Vec<MergedPullRequest>, Vec<MainRun>) {
    let make = |title: &str, repo: &str, opened: &str, merged: &str| {
        in_repo(
            pull_request(title, "", opened, merged, None, false, None),
            repo,
        )
    };
    let pull_requests = vec![
        make(
            "feat: a",
            "acme/app",
            "2026-11-22T08:00:00Z",
            "2026-11-22T10:00:00Z",
        ),
        make(
            "fix: b",
            "acme/app",
            "2026-11-22T09:00:00Z",
            "2026-11-22T10:00:00Z",
        ),
        make(
            "docs: c",
            "acme/web",
            "2026-11-23T08:00:00Z",
            "2026-11-23T12:00:00Z",
        ),
        make(
            "feat: d",
            "acme/web",
            "2026-11-23T08:00:00Z",
            "2026-11-23T08:30:00Z",
        ),
        make(
            "Revert \"feat: d\"",
            "acme/web",
            "2026-11-24T08:00:00Z",
            "2026-11-24T08:10:00Z",
        ),
    ];
    let runs = vec![
        run_in("acme/app", "a1", "2026-11-23T10:00:00Z", Verdict::Failed),
        run_in("acme/app", "a2", "2026-11-23T12:00:00Z", Verdict::Passed),
        run_in("acme/web", "w1", "2026-11-23T09:00:00Z", Verdict::Passed),
        run_in("acme/web", "w2", "2026-11-24T09:00:00Z", Verdict::Passed),
    ];
    (pull_requests, runs)
}

fn evaluate_three_days(pull_requests: &[MergedPullRequest], runs: &[MainRun]) -> TeamEvaluation {
    let costs = [(date("2026-11-23"), 9.0)];
    let input = Input {
        now: at("2026-11-24T12:00:00Z"),
        offset: UtcOffset::UTC,
        days: 3,
        pull_requests,
        runs,
        cost_by_day: Some(&costs),
    };
    evaluate(team(), &input)
}

#[test]
fn each_repository_has_its_own_counts_lead_times_and_red_time_and_the_teams_are_as_before() {
    let (pull_requests, runs) = two_repositories();
    let team = evaluate_three_days(&pull_requests, &runs);
    let [app, web] = &team.by_repository[..] else {
        panic!("two repositories: {:?}", team.by_repository);
    };
    assert_eq!(
        (app.repo.as_str(), web.repo.as_str()),
        ("acme/app", "acme/web")
    );

    assert_eq!(app.summary.merged, counts(1, 1, 0, 0));
    assert_eq!(app.summary.reverts, 0);
    assert_eq!(
        app.summary.pr_lead_median_seconds,
        Some(5_400),
        "2 h and 1 h"
    );
    assert_eq!(app.summary.main_red_seconds, 7_200);
    assert_eq!(app.summary.longest_red_seconds, 7_200);

    assert_eq!(web.summary.merged, counts(1, 0, 1, 0));
    assert_eq!(web.summary.reverts, 1);
    assert_eq!(
        web.summary.pr_lead_median_seconds,
        Some(1_800),
        "10 min, 30 min, 4 h"
    );
    assert_eq!(web.summary.main_red_seconds, 0, "never red");
    assert_eq!(web.summary.longest_red_seconds, 0);

    assert_eq!(
        app.summary.cost_per_merged_pr_usd, None,
        "tokens are the team's, by day"
    );
    assert_eq!(web.summary.cost_per_merged_pr_usd, None);

    let whole = &team.summary;
    assert_eq!(whole.merged, counts(2, 1, 1, 0));
    assert_eq!(whole.reverts, 1);
    assert_eq!(whole.main_red_seconds, 7_200);
    assert_eq!(
        whole.pr_lead_median_seconds,
        Some(3_600),
        "five pull requests"
    );
    assert_eq!(
        whole.cost_per_merged_pr_usd,
        Some(1.8),
        "9 dollars over five"
    );
}

#[test]
fn a_team_with_one_active_repository_or_none_has_no_breakdown_and_a_quiet_one_is_not_listed() {
    let (pull_requests, runs) = two_repositories();
    let only_app: Vec<_> = pull_requests
        .iter()
        .filter(|one| one.repo == "acme/app")
        .cloned()
        .collect();
    let app_runs: Vec<_> = runs
        .iter()
        .filter(|one| one.repo == "acme/app")
        .cloned()
        .collect();
    assert!(evaluate_three_days(&only_app, &app_runs)
        .by_repository
        .is_empty());
    assert!(evaluate_three_days(&[], &[]).by_repository.is_empty());

    // A repository whose only pull request merged before the period has nothing in it.
    let mut old = pull_requests.clone();
    for one in old.iter_mut().filter(|one| one.repo == "acme/web") {
        one.merged_at = at("2026-10-01T00:00:00Z");
    }
    let found = evaluate_three_days(&old, &app_runs).by_repository;
    assert!(found.is_empty(), "{found:?}");

    // A repository with only a CI run is listed.
    let ci_only = [run_in(
        "acme/web",
        "w1",
        "2026-11-23T09:00:00Z",
        Verdict::Passed,
    )];
    let all_runs: Vec<_> = app_runs.iter().chain(&ci_only).cloned().collect();
    let found = evaluate_three_days(&only_app, &all_runs).by_repository;
    assert_eq!(found.len(), 2);
    assert_eq!(found[1].summary.merged, counts(0, 0, 0, 0));
}

#[test]
fn a_repository_that_was_red_through_the_whole_period_is_listed_though_nothing_happened_in_it() {
    let (pull_requests, mut runs) = two_repositories();
    // acme/web's main went red before the period began, and no run has finished since: its red time is still
    // counted in the team's, so the repository has to be listed for the numbers to add up.
    runs.retain(|one| one.repo != "acme/web");
    runs.push(run_in(
        "acme/web",
        "w0",
        "2026-11-10T00:00:00Z",
        Verdict::Failed,
    ));
    let only_app: Vec<_> = pull_requests
        .iter()
        .filter(|one| one.repo == "acme/app")
        .cloned()
        .collect();
    let team = evaluate_three_days(&only_app, &runs);
    let [app, web] = &team.by_repository[..] else {
        panic!("the red repository is listed: {:?}", team.by_repository);
    };
    assert_eq!(
        (app.repo.as_str(), web.repo.as_str()),
        ("acme/app", "acme/web")
    );
    assert_eq!(web.summary.merged, counts(0, 0, 0, 0));
    let whole = 2 * 86_400 + 12 * 3_600;
    assert_eq!(
        web.summary.main_red_seconds, whole,
        "red from the period's start (the 22nd) to now (the 24th at 12:00): {}",
        web.summary.main_red_seconds
    );
    assert!(
        team.summary.main_red_seconds >= web.summary.main_red_seconds
            && team.summary.main_red_seconds
                <= app.summary.main_red_seconds + web.summary.main_red_seconds,
        "the team's red time is between the longest and the sum"
    );
}
