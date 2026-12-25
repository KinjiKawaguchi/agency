//! A team's delivery evaluation over the federation route, end to end: worked out on the node the team
//! runs on from the facts its delivery source reads, and read there by a member over a signed path that
//! names the range. The org's evaluation, over every team of an org, is in `evaluation_org.rs`.
mod common;

use agency_proto::clock;
use agency_proto::evaluation::Evaluation;
use common::evaluation::{at, client_evaluation, configure, facts, federated, path};
use common::{alice, id, joined_bob, memory_runtime, node_with, read_delivery_on};
use reqwest::Client;

#[tokio::test]
async fn a_member_reads_the_evaluation_of_a_team_that_has_repositories() {
    let (alice, _) = alice().await;
    configure(&alice);
    alice.delivery.0.lock().unwrap().facts = Some(Ok(facts()));
    let bob = joined_bob(&alice).await;

    let (status, answer) = federated(&alice, &bob, &id("bob"), &path(14), &path(14)).await;
    assert_eq!(status, 200, "{answer}");
    let evaluation: Evaluation = serde_json::from_value(answer).unwrap();
    assert_eq!(evaluation.check(&id("acme"), 14), Ok(()));
    assert!(evaluation.unavailable.is_empty());
    let team = &evaluation.teams[0];
    assert_eq!(team.team, id("app"));
    assert_eq!(
        (team.from.as_str(), team.until.as_str()),
        ("2026-11-11", "2026-11-24")
    );
    assert_eq!(team.summary.merged.feat, 1);
    let features = team.summary.new_feature.as_ref().expect("a feature merged");
    assert_eq!(
        (
            features.merged,
            features.pr_lead_median_seconds,
            features.issue_lead_median_seconds
        ),
        (1, Some(3600), Some(10_800))
    );
    assert_eq!(team.summary.pr_lead_median_seconds, Some(3600));
    assert_eq!(team.summary.issue_lead_median_seconds, Some(10_800));
    assert_eq!(
        team.summary.main_red_seconds, 3600,
        "red since 11:00, and now is 12:00"
    );

    let asked = alice.delivery.0.lock().unwrap().asked.clone();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].0.repos, ["acme/app"]);
    assert_eq!(asked[0].0.host, None, "github.com is not named");
    assert_eq!(asked[0].1, at("2026-11-11T00:00:00Z"), "the period's start");
}

/// What the team's evaluation says of cost when its runtime reports `usage` (`None`: it reports none), as the client sees the JSON.
async fn cost_answer(usage: Option<serde_json::Value>) -> serde_json::Value {
    let (alice, memory) = alice().await;
    configure(&alice);
    alice.delivery.0.lock().unwrap().facts = Some(Ok(facts()));
    memory.lock().unwrap().usage = usage.map(|usage| serde_json::from_value(usage).unwrap());
    let (status, answer) = client_evaluation(&alice, "?days=14").await;
    assert_eq!(status, 200, "{answer}");
    let evaluation: Evaluation = serde_json::from_value(answer.clone()).unwrap();
    assert_eq!(evaluation.check(&id("acme"), 14), Ok(()));
    answer["teams"][0].clone()
}

#[tokio::test]
async fn a_team_whose_runtime_reports_no_usage_has_no_cost_not_a_cost_of_zero() {
    let team = cost_answer(None).await;
    assert_eq!(
        team["summary"]["merged"]["feat"], 1,
        "something merged: the cost is the only thing missing"
    );
    assert!(
        team["summary"].get("costPerMergedPrUsd").is_none(),
        "{team}"
    );
    let days = team["byDay"].as_array().unwrap();
    assert!(!days.is_empty());
    assert!(
        days.iter().all(|day| day.get("costUsd").is_none()),
        "{team}"
    );
    assert!(team.get("usageKnown").is_none(), "{team}");
}

#[tokio::test]
async fn a_team_whose_usage_is_known_and_cost_nothing_has_a_cost_of_zero() {
    let team = cost_answer(Some(serde_json::json!({
        "org": "acme", "team": "app", "days": 14, "generatedAt": "2026-11-24T12:00:00Z", "byDay": [], "byPerson": []
    })))
    .await;
    assert_eq!(team["summary"]["costPerMergedPrUsd"], 0.0, "{team}");
    let days = team["byDay"].as_array().unwrap();
    assert!(!days.is_empty());
    assert!(days.iter().all(|day| day["costUsd"] == 0.0), "{team}");
    assert_eq!(team["usageKnown"], true, "{team}");
}

#[tokio::test]
async fn a_team_with_two_repositories_reports_each_ones_numbers_beside_its_own() {
    let (alice, _) = alice().await;
    alice
        .node
        .update_config(|config| {
            let team = config.teams.remove(0);
            config.teams.insert(
                0,
                team.with_delivery(vec!["acme/app".into(), "acme/web".into()]),
            );
        })
        .unwrap();
    let mut both = facts();
    let mut in_web = both.pull_requests[0].clone();
    in_web.repo = "acme/web".into();
    in_web.number = 7;
    in_web.title = "fix(web): a crash".into();
    both.pull_requests.push(in_web);
    alice.delivery.0.lock().unwrap().facts = Some(Ok(both));
    let bob = joined_bob(&alice).await;

    let (status, answer) = federated(&alice, &bob, &id("bob"), &path(14), &path(14)).await;
    assert_eq!(status, 200, "{answer}");
    let evaluation: Evaluation = serde_json::from_value(answer).unwrap();
    assert_eq!(evaluation.check(&id("acme"), 14), Ok(()));
    let team = &evaluation.teams[0];
    let [app, web] = &team.by_repository[..] else {
        panic!("two repositories: {:?}", team.by_repository);
    };
    assert_eq!(
        (app.repo.as_str(), web.repo.as_str()),
        ("acme/app", "acme/web")
    );
    assert_eq!((app.summary.merged.feat, app.summary.merged.fix), (1, 0));
    assert_eq!((web.summary.merged.feat, web.summary.merged.fix), (0, 1));
    assert_eq!(
        (app.summary.main_red_seconds, web.summary.main_red_seconds),
        (3600, 0),
        "the red run is acme/app's"
    );
    assert_eq!(team.summary.merged.feat + team.summary.merged.fix, 2);
    assert_eq!(team.summary.main_red_seconds, 3600);
}

const PARTICIPANTS: &str = include_str!("../../../testdata/participantmetrics.sample.json");

/// alice's evaluation of `acme/app` over 14 days as bob reads it, and what her runtime was asked.
async fn evaluation_with_participants(
    report: Option<agency_proto::participant_metrics::ParticipantMetrics>,
    offset_hours: i8,
) -> (agency_proto::evaluation::TeamEvaluation, Vec<(u32, i32)>) {
    evaluation_cut_at(report, offset_hours, None).await
}

/// The same, with the runtime's report cut at `cut_at_minutes` (the node's time zone when `None`).
async fn evaluation_cut_at(
    report: Option<agency_proto::participant_metrics::ParticipantMetrics>,
    offset_hours: i8,
    cut_at_minutes: Option<i32>,
) -> (agency_proto::evaluation::TeamEvaluation, Vec<(u32, i32)>) {
    let (alice, memory) = alice().await;
    configure(&alice);
    alice.delivery.0.lock().unwrap().facts = Some(Ok(facts()));
    alice
        .clock
        .set_utc_offset(agency_proto::clock::UtcOffset::from_hms(offset_hours, 0, 0).unwrap());
    memory.lock().unwrap().participants = report.map(|report| {
        // A runtime that was asked for the node's time zone has cut its days there.
        agency_proto::participant_metrics::ParticipantMetrics {
            utc_offset_minutes: cut_at_minutes.unwrap_or(i32::from(offset_hours) * 60),
            ..report
        }
    });
    // alice owns the team and reads it through her own Client API.
    let (status, answer) = client_evaluation(&alice, "?days=14").await;
    assert_eq!(status, 200, "{answer}");
    let evaluation: Evaluation = serde_json::from_value(answer).unwrap();
    assert_eq!(evaluation.check(&id("acme"), 14), Ok(()));
    let asks = memory.lock().unwrap().participant_asks.clone();
    (evaluation.teams[0].clone(), asks)
}

#[tokio::test]
async fn the_participants_of_a_runtime_that_reports_them_are_in_the_evaluation_at_the_nodes_time_zone(
) {
    let report = serde_json::from_str(PARTICIPANTS).unwrap();
    let (team, asks) = evaluation_with_participants(Some(report), 9).await;
    assert_eq!(asks, [(14, 540)], "the range, and the node's own time zone");
    let names: Vec<&str> = team.participants.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["backend", "lead", "reviewer"]);
    let backend = &team.participants[0];
    assert_eq!(
        (
            backend.busy_seconds,
            backend.waiting_seconds,
            backend.idle_seconds
        ),
        (30_600, 2_400, 4_800)
    );
    assert_eq!(backend.cost_usd, 8.45);
    assert_eq!(
        (backend.merged, backend.cost_per_merged_pr_usd),
        (1, Some(8.45)),
        "#101 is backend's, and it is the one pull request merged"
    );
    assert_eq!(team.unattributed_merged, 0);
    assert_eq!(
        team.summary.merged.feat, 1,
        "the delivery numbers are the same as without participants"
    );
}

#[tokio::test]
async fn what_each_participant_did_is_the_team_owners_and_no_other_members() {
    let (alice, memory) = alice().await;
    configure(&alice);
    alice.delivery.0.lock().unwrap().facts = Some(Ok(facts()));
    memory.lock().unwrap().participants = Some(serde_json::from_str(PARTICIPANTS).unwrap());
    memory
        .lock()
        .unwrap()
        .participants
        .as_mut()
        .unwrap()
        .utc_offset_minutes = 0;
    let bob = joined_bob(&alice).await;

    // bob, a member of the org who does not own the team, reads it from his own node's route (which
    // asks alice's node over the signed read) and directly.
    let (status, answer) = client_evaluation(&bob, "?days=7").await;
    assert_eq!(status, 200, "{answer}");
    let through_bob: Evaluation = serde_json::from_value(answer).unwrap();
    let (status, answer) = federated(&alice, &bob, &id("bob"), &path(14), &path(14)).await;
    assert_eq!(status, 200, "{answer}");
    let direct: Evaluation = serde_json::from_value(answer).unwrap();
    // (Two reads of the same days would be the same signed read, which a node answers once.)
    for (read, days) in [(&through_bob, 7), (&direct, 14)] {
        let team = &read.teams[0];
        assert!(
            team.participants.is_empty() && team.unattributed_merged == 0,
            "{team:?}"
        );
        assert_eq!(team.summary.merged.feat, 1, "the team's numbers are there");
        assert_eq!(read.check(&id("acme"), days), Ok(()));
    }
    assert!(
        memory.lock().unwrap().participant_asks.is_empty(),
        "the runtime is not even asked for a reader who may not see the answer"
    );

    let (status, answer) = client_evaluation(&alice, "?days=14").await;
    assert_eq!(status, 200, "{answer}");
    let mine: Evaluation = serde_json::from_value(answer).unwrap();
    assert_eq!(mine.teams[0].participants.len(), 3, "the owner reads it");
    assert_eq!(memory.lock().unwrap().participant_asks.len(), 1);

    // A node that hosts a team another member owns does not show its owner's team's participants to the
    // account of the node either: the owner of the team is the one who reads them.
    alice
        .node
        .update_config(|config| config.teams[0].owner = id("bob"))
        .unwrap();
    let (status, answer) = client_evaluation(&alice, "?days=30").await;
    assert_eq!(status, 200, "{answer}");
    let hosted_for_bob: Evaluation = serde_json::from_value(answer).unwrap();
    assert!(hosted_for_bob.teams[0].participants.is_empty());
    assert_eq!(
        memory.lock().unwrap().participant_asks.len(),
        1,
        "and it is not asked"
    );
}

#[tokio::test]
async fn a_runtime_that_does_not_report_participants_or_reports_the_wrong_ones_leaves_them_out() {
    let (without, _) = evaluation_with_participants(None, 0).await;
    assert!(without.participants.is_empty() && without.unattributed_merged == 0);
    assert_eq!(without.summary.merged.feat, 1);

    let mut another_team: agency_proto::participant_metrics::ParticipantMetrics =
        serde_json::from_str(PARTICIPANTS).unwrap();
    another_team.team = id("other");
    let (wrong, asks) = evaluation_with_participants(Some(another_team), 0).await;
    assert_eq!(asks, [(14, 0)], "it was asked");
    assert!(
        wrong.participants.is_empty(),
        "but a report of another team is not used"
    );
    assert_eq!(
        wrong.summary.merged.feat, 1,
        "and the numbers do not wait for it"
    );

    // A runtime that cut its days in another time zone than the node's is not used.
    let (elsewhere, _) = {
        let report = serde_json::from_str(PARTICIPANTS).unwrap();
        evaluation_cut_at(Some(report), 0, Some(540)).await
    };
    assert!(elsewhere.participants.is_empty());

    let mut malformed: agency_proto::participant_metrics::ParticipantMetrics =
        serde_json::from_str(PARTICIPANTS).unwrap();
    malformed.participants[0].by_day[0].cost_usd = -1.0;
    let (bad, _) = evaluation_with_participants(Some(malformed), 0).await;
    assert!(
        bad.participants.is_empty(),
        "nor a report that is not well formed"
    );
}

#[tokio::test]
async fn a_team_without_repositories_or_whose_facts_cannot_be_read_is_unavailable_with_a_reason() {
    let (alice, _) = alice().await;
    let bob = joined_bob(&alice).await;

    let (status, answer) = federated(&alice, &bob, &id("bob"), &path(7), &path(7)).await;
    assert_eq!(status, 200, "not an error: the reason is the answer");
    let evaluation: Evaluation = serde_json::from_value(answer).unwrap();
    assert!(evaluation.teams.is_empty());
    assert_eq!(evaluation.unavailable[0].team, id("app"));
    assert!(evaluation.unavailable[0].reason.contains("no repositories"));
    assert_eq!(evaluation.check(&id("acme"), 7), Ok(()));
    assert!(
        alice.delivery.0.lock().unwrap().asked.is_empty(),
        "GitHub is not asked"
    );

    bob.clock.advance(clock::Duration::seconds(1));
    configure(&alice);
    alice.delivery.0.lock().unwrap().facts =
        Some(Err("GitHub's rate limit is used up for now".into()));
    let (status, answer) = federated(&alice, &bob, &id("bob"), &path(7), &path(7)).await;
    assert_eq!(status, 200);
    assert_eq!(
        answer["unavailable"][0]["reason"],
        "GitHub's rate limit is used up for now"
    );
    assert_eq!(answer["teams"], serde_json::json!([]));
}

#[tokio::test]
async fn a_team_on_a_github_host_of_its_own_is_read_from_that_host() {
    let (alice, _) = alice().await;
    read_delivery_on(&alice, "git.example.test");
    alice.delivery.0.lock().unwrap().facts = Some(Ok(facts()));
    let bob = joined_bob(&alice).await;

    let (status, answer) = federated(&alice, &bob, &id("bob"), &path(14), &path(14)).await;
    assert_eq!(status, 200, "{answer}");
    let asked = alice.delivery.0.lock().unwrap().asked.clone();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].0.host.as_deref(), Some("git.example.test"));
    assert_eq!(asked[0].0.repos, ["acme/app"]);

    bob.clock.advance(clock::Duration::seconds(1));
    alice.delivery.0.lock().unwrap().facts = Some(Err(
        "the GitHub host the team names did not answer the request".into(),
    ));
    let (_, answer) = federated(&alice, &bob, &id("bob"), &path(7), &path(7)).await;
    assert_eq!(
        answer["unavailable"][0]["reason"],
        "the GitHub host the team names did not answer the request",
        "the reason a host could not be read goes to the reader as it is"
    );
}

#[tokio::test]
async fn the_signature_names_the_range_and_only_a_member_reads() {
    let (alice, _) = alice().await;
    configure(&alice);
    alice.delivery.0.lock().unwrap().facts = Some(Ok(facts()));
    let bob = joined_bob(&alice).await;
    let bob_id = id("bob");

    assert_eq!(
        federated(&alice, &bob, &bob_id, &path(1), &path(90))
            .await
            .0,
        404,
        "another range"
    );
    assert_eq!(
        federated(
            &alice,
            &bob,
            &bob_id,
            "/fed/v1/teams/acme/app/usage?days=7",
            &path(7)
        )
        .await
        .0,
        404,
        "a usage signature does not read an evaluation"
    );
    assert_eq!(
        federated(&alice, &bob, &bob_id, &path(0), &path(0)).await.0,
        400
    );
    assert_eq!(
        federated(&alice, &bob, &bob_id, &path(91), &path(91))
            .await
            .0,
        400
    );
    let unsigned = Client::new()
        .get(format!("{}{}", alice.url(), path(7)))
        .send()
        .await
        .unwrap();
    assert_eq!(unsigned.status(), 404);

    let carol = node_with("carol", memory_runtime().0, None).await;
    let copy = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    carol.node.store().save_org(&copy).unwrap();
    assert_eq!(
        federated(&alice, &carol, &id("carol"), &path(7), &path(7))
            .await
            .0,
        404,
        "a non-member"
    );
    assert!(
        alice.delivery.0.lock().unwrap().asked.is_empty(),
        "none of them reached GitHub"
    );
}
