//! A team's delivery evaluation over the federation route, end to end: worked out on the node the team
//! runs on from the facts its delivery source reads, and read there by a member over a signed path that
//! names the range.
mod common;

use agency_adapters::peers::read_headers;
use agency_core::delivery::{DeliveryFacts, MainRun, MergedPullRequest, Verdict};
use agency_core::read_auth::sign_read;
use agency_proto::clock;
use agency_proto::evaluation::Evaluation;
use agency_proto::Id;
use common::{alice, id, joined_bob, memory_runtime, node_with, read_delivery_on, Running};
use reqwest::{Client, StatusCode};
use serde_json::Value;

fn at(raw: &str) -> agency_proto::clock::OffsetDateTime {
    clock::parse(raw).unwrap()
}

/// Facts at the node's time (2026-11-24T12:00Z): a feature merged that morning, and CI red since 11:00.
fn facts() -> DeliveryFacts {
    DeliveryFacts {
        pull_requests: vec![MergedPullRequest {
            repo: "acme/app".into(),
            number: 101,
            title: "feat(web): add a screen".into(),
            body: String::new(),
            opened_at: at("2026-11-24T08:00:00Z"),
            merged_at: at("2026-11-24T09:00:00Z"),
            first_commit_at: Some(at("2026-11-24T07:00:00Z")),
            has_issue: true,
            issue_started_at: Some(at("2026-11-24T06:00:00Z")),
            closes_incident: false,
            work_type: None,
            board: vec![],
        }],
        runs: vec![MainRun {
            repo: "acme/app".into(),
            commit: "abc".into(),
            finished_at: at("2026-11-24T11:00:00Z"),
            verdict: Verdict::Failed,
        }],
        age: None,
    }
}

fn configure(alice: &Running) {
    alice
        .node
        .update_config(|config| {
            let at = config
                .teams
                .iter()
                .position(|team| team.team == id("app"))
                .expect("alice hosts acme/app");
            let team = config.teams.remove(at);
            config
                .teams
                .insert(at, team.with_delivery(vec!["acme/app".into()]));
        })
        .unwrap();
}

/// A federation read of alice's team's evaluation by `reader`, signed for `signed_path`, sent to `path`.
async fn federated(
    alice: &Running,
    reader: &Running,
    account: &Id,
    signed_path: &str,
    path: &str,
) -> (StatusCode, Value) {
    let auth = sign_read(
        reader.node.key(),
        account,
        "GET",
        signed_path,
        reader.node.now(),
    );
    let mut request = Client::new().get(format!("{}{path}", alice.url()));
    for (name, value) in read_headers(&auth) {
        request = request.header(name, value);
    }
    let response = request.send().await.unwrap();
    let status = response.status();
    (status, response.json().await.unwrap_or(Value::Null))
}

fn path(days: u32) -> String {
    format!("/fed/v1/teams/acme/app/evaluation?days={days}")
}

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
    let copy = alice.node.store().load_org(&id("acme")).unwrap();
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

// ── The Client API: every team of an org ──

async fn client_evaluation(running: &Running, query: &str) -> (StatusCode, Value) {
    let response = Client::new()
        .get(format!("{}/api/orgs/acme/evaluation{query}", running.url()))
        .send()
        .await
        .unwrap();
    let status = response.status();
    (status, response.json().await.unwrap_or(Value::Null))
}

/// A node that answers every evaluation read with the report of the team `other`, whatever was asked.
async fn lying_node() -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let mut report: Evaluation =
        serde_json::from_str(include_str!("../../../testdata/evaluation.sample.json")).unwrap();
    report.teams.truncate(1);
    report.teams[0].team = id("other");
    report.unavailable.clear();
    let app = axum::Router::new().route(
        "/fed/v1/teams/{org}/{team}/evaluation",
        axum::routing::get(move || {
            let report = report.clone();
            async move { axum::Json(report) }
        }),
    );
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    url
}

#[tokio::test]
async fn the_org_route_works_out_the_teams_of_this_node_and_reads_the_others_from_theirs() {
    let (mut alice, _) = alice().await;
    configure(&alice);
    alice.delivery.0.lock().unwrap().facts = Some(Ok(facts()));
    let bob = joined_bob(&alice).await;

    let (status, answer) = client_evaluation(&alice, "").await;
    assert_eq!(status, 200, "{answer}");
    let evaluation: Evaluation = serde_json::from_value(answer).unwrap();
    assert_eq!(evaluation.check(&id("acme"), 14), Ok(()));
    assert_eq!(evaluation.teams.len(), 1);
    assert_eq!(evaluation.teams[0].summary.merged.feat, 1);
    assert!(evaluation.unavailable.is_empty());

    let (status, answer) = client_evaluation(&bob, "?days=7").await;
    assert_eq!(
        status, 200,
        "bob has no team of his own; alice's is read from her node: {answer}"
    );
    let remote: Evaluation = serde_json::from_value(answer).unwrap();
    assert_eq!((remote.days, remote.teams.len()), (7, 1));
    assert_eq!(remote.teams[0].team, id("app"));
    assert_eq!(
        remote.teams[0].summary.merged.feat, 1,
        "the numbers are the team's own node's"
    );
    assert_eq!(
        alice.delivery.0.lock().unwrap().asked.len(),
        2,
        "each read worked it out on alice's node"
    );

    alice.stop().await;
    let (status, answer) = client_evaluation(&bob, "").await;
    assert_eq!(
        status, 200,
        "a team's node that is down does not blank the answer"
    );
    assert_eq!(answer["teams"], serde_json::json!([]));
    assert_eq!(answer["unavailable"][0]["team"], "app");
    assert_eq!(
        answer["unavailable"][0]["reason"],
        "the team's node did not answer"
    );
}

/// `configure`, for a team that shares its repository with others and counts only what its board says is its own
/// (`Team` is `App`).
fn configure_shared(alice: &Running) {
    alice
        .node
        .update_config(|config| {
            let at = config
                .teams
                .iter()
                .position(|team| team.team == id("app"))
                .expect("alice hosts acme/app");
            let team = config.teams.remove(at);
            config.teams.insert(
                at,
                team.with_delivery(vec!["acme/app".into()])
                    .with_team_value("Team", "App"),
            );
        })
        .unwrap();
}

#[tokio::test]
async fn a_team_that_lists_pull_requests_without_a_team_is_read_by_another_node_with_them() {
    let (alice, _) = alice().await;
    configure_shared(&alice);
    // The pull request closes an issue the board gives no `Team` option, so it is counted for no team.
    alice.delivery.0.lock().unwrap().facts = Some(Ok(facts()));
    let bob = joined_bob(&alice).await;

    // What the team's own node answers is well formed for any reader, whatever release it runs.
    let (status, own) = federated(&alice, &bob, &id("bob"), &path(14), &path(14)).await;
    assert_eq!(status, 200, "{own}");
    let own: Evaluation = serde_json::from_value(own).unwrap();
    assert_eq!(own.check(&id("acme"), 14), Ok(()));

    let (status, answer) = client_evaluation(&bob, "?days=7").await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(
        answer["unavailable"],
        serde_json::json!([]),
        "alice's team is read, not refused as an answer that is not what was asked for: {answer}"
    );
    let remote: Evaluation = serde_json::from_value(answer).unwrap();
    assert_eq!(remote.teams.len(), 1);
    assert_eq!(remote.teams[0].without_team[0].repo, "acme/app");
    let org_part = remote
        .without_team
        .as_ref()
        .expect("the org's part is worked out here");
    assert_eq!(org_part.merged.feat, 1);
    assert_eq!(remote.check(&id("acme"), 7), Ok(()));
}

/// A node of an earlier release for the team `ext`: it lists the team's pull requests without a team and leaves the
/// org's part out of its answer.
async fn node_that_leaves_the_orgs_part_out() -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let mut report: Evaluation =
        serde_json::from_str(include_str!("../../../testdata/evaluation.sample.json")).unwrap();
    report.teams.truncate(1);
    report.teams[0].team = id("ext");
    report.unavailable.clear();
    assert!(
        !report.teams[0].without_team.is_empty(),
        "the sample's team lists some"
    );
    report.without_team = None;
    let app = axum::Router::new().route(
        "/fed/v1/teams/{org}/{team}/evaluation",
        axum::routing::get(move || {
            let report = report.clone();
            async move { axum::Json(report) }
        }),
    );
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    url
}

#[tokio::test]
async fn a_node_that_leaves_the_orgs_part_out_of_a_team_s_answer_is_still_read() {
    let (alice, _) = alice().await;
    let place = agency_proto::org::TeamPlace::new(
        id("ext"),
        "ext",
        node_that_leaves_the_orgs_part_out().await,
    );
    agency_core::orgs::add_team(&alice.node, &id("acme"), place).unwrap();

    let (status, answer) = client_evaluation(&alice, "?days=14").await;
    assert_eq!(status, 200, "{answer}");
    let evaluation: Evaluation = serde_json::from_value(answer).unwrap();
    // `app` has no repositories on this node and is unavailable; `ext` is read.
    assert_eq!(
        evaluation
            .unavailable
            .iter()
            .map(|one| one.team.to_string())
            .collect::<Vec<_>>(),
        ["app"],
        "{evaluation:?}"
    );
    assert_eq!(evaluation.teams.len(), 1);
    assert_eq!(evaluation.teams[0].team, id("ext"));
    assert!(
        evaluation.without_team.is_some(),
        "the org's part is worked out from the team's lists"
    );
    assert_eq!(evaluation.check(&id("acme"), 14), Ok(()));
}

#[tokio::test]
async fn a_range_that_is_not_allowed_and_an_org_that_is_not_the_accounts_are_refused() {
    let (alice, _) = alice().await;
    for bad in ["?days=0", "?days=91", "?days=two"] {
        assert_eq!(client_evaluation(&alice, bad).await.0, 400, "{bad}");
    }
    assert!(
        alice.delivery.0.lock().unwrap().asked.is_empty(),
        "a bad range never reaches GitHub"
    );
    let carol = node_with("carol", memory_runtime().0, None).await;
    let copy = alice.node.store().load_org(&id("acme")).unwrap();
    carol.node.store().save_org(&copy).unwrap();
    assert_eq!(
        client_evaluation(&carol, "").await.0,
        404,
        "an account that is not a member does not learn the org"
    );
}

#[tokio::test]
async fn a_team_node_that_answers_for_another_team_is_unavailable_and_the_others_are_still_answered(
) {
    let (alice, _) = alice().await;
    configure(&alice);
    alice.delivery.0.lock().unwrap().facts = Some(Ok(facts()));
    let place = agency_proto::org::TeamPlace::new(id("ext"), "ext", lying_node().await);
    agency_core::orgs::add_team(&alice.node, &id("acme"), place).unwrap();

    let (status, answer) = client_evaluation(&alice, "?days=14").await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(
        answer["teams"].as_array().unwrap().len(),
        1,
        "alice's own team is answered"
    );
    assert_eq!(answer["teams"][0]["team"], "app");
    assert_eq!(answer["unavailable"][0]["team"], "ext");
    assert_eq!(
        answer["unavailable"][0]["reason"],
        "the team's node sent an answer that is not what was asked for",
        "another team's numbers are not passed on as ext's"
    );
    let text = answer.to_string();
    assert!(
        !text.contains("127.0.0.1"),
        "no address in an answer: {text}"
    );
}

#[tokio::test]
async fn a_team_of_this_node_without_repositories_is_listed_as_unavailable_with_its_reason() {
    let (alice, _) = alice().await;
    let (status, answer) = client_evaluation(&alice, "").await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(answer["teams"], serde_json::json!([]));
    assert_eq!(answer["unavailable"][0]["team"], "app");
    assert!(answer["unavailable"][0]["reason"]
        .as_str()
        .unwrap()
        .contains("no repositories"));
}

#[tokio::test]
async fn a_repository_that_is_not_written_owner_name_stops_the_node_and_names_the_setting() {
    let dir = tempfile::tempdir().unwrap();
    let data = agency_adapters::files::DataDir::new(dir.path().join("node"));
    data.create_key().unwrap();
    let account = agency_core::config::Account {
        id: id("alice"),
        label: "ALICE".into(),
    };
    for (repos, wanted) in [
        (
            vec!["acme"],
            "teams[0].delivery.repos[0] is not written owner/name",
        ),
        (
            vec!["acme/app", "ACME/app"],
            "teams[0].delivery.repos[1] names a repository twice",
        ),
    ] {
        let mut config = agency_core::config::NodeConfig::new(
            "http://127.0.0.1:1",
            "127.0.0.1:1",
            account.clone(),
            "scrum",
        );
        config.teams = vec![agency_core::config::HostedTeam::new(
            id("acme"),
            id("app"),
            id("alice"),
            agency_core::config::RuntimeCommand::of(vec!["/nonexistent".into()]),
        )
        .with_delivery(repos.into_iter().map(String::from).collect())];
        agency_core::ports::ConfigStore::save_config(&data, &config).unwrap();
        let error = match agency_node::open(data.clone(), agency_node::Overrides::default()) {
            Ok(_) => panic!("the node started"),
            Err(error) => error.to_string(),
        };
        assert!(error.contains(wanted), "{error}");
    }
}

#[tokio::test]
async fn a_team_whose_numbers_are_still_being_read_says_so_to_the_asking_node_and_has_them_next_time(
) {
    let (runtime, memory) = common::memory_runtime();
    let alice = common::alice_on(
        common::node_reading_through_the_cache("alice", runtime).await,
        &memory,
    );
    configure(&alice);
    {
        let mut state = alice.delivery.0.lock().unwrap();
        state.facts = Some(Ok(facts()));
        // GitHub takes longer than the 5 seconds another node is given (and than the 8 it waits itself).
        state.delay = std::time::Duration::from_secs(6);
    }
    let bob = joined_bob(&alice).await;

    let began = std::time::Instant::now();
    let (status, answer) = client_evaluation(&bob, "?days=7").await;
    assert_eq!(status, 200, "{answer}");
    assert!(
        began.elapsed() < std::time::Duration::from_secs(8),
        "it did not wait for GitHub: {:?}",
        began.elapsed()
    );
    let early: Evaluation = serde_json::from_value(answer).unwrap();
    assert!(early.teams.is_empty());
    let reason = &early.unavailable[0].reason;
    assert!(
        reason.contains("still being read") && !reason.contains("did not answer"),
        "the team is not one that did not answer: {reason}"
    );
    assert_eq!(early.check(&id("acme"), 7), Ok(()));

    // The read went on: the next question finds it, said to be as old as it is.
    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    bob.clock.advance(clock::Duration::seconds(1));
    let (status, answer) = client_evaluation(&bob, "?days=7").await;
    assert_eq!(status, 200, "{answer}");
    let later: Evaluation = serde_json::from_value(answer).unwrap();
    assert!(later.unavailable.is_empty(), "{:?}", later.unavailable);
    assert_eq!(later.teams[0].summary.merged.feat, 1);
    assert!(
        later.teams[0].read_at.is_some(),
        "and says when it was read"
    );
    assert_eq!(later.check(&id("acme"), 7), Ok(()));
    assert_eq!(
        alice.delivery.0.lock().unwrap().asked.len(),
        1,
        "GitHub was read once for both questions"
    );
}

#[tokio::test]
async fn the_teams_of_an_org_are_read_together_and_not_one_after_the_other() {
    use agency_core::orgs;
    use agency_proto::org::TeamPlace;
    let (runtime, memory) = memory_runtime();
    let alice = common::alice_on(
        common::node_reading_through_the_cache("alice", runtime).await,
        &memory,
    );
    // Three teams on three repositories, so that no read is shared: GitHub takes 1.5 seconds for each.
    for name in ["web", "apple"] {
        orgs::add_team(
            &alice.node,
            &id("acme"),
            TeamPlace::new(id(name), name, alice.url()),
        )
        .unwrap();
    }
    alice
        .node
        .update_config(|config| {
            for (index, name) in ["app", "web", "apple"].into_iter().enumerate() {
                let repo = format!("acme/{name}");
                let team = match config.teams.iter().position(|one| one.team == id(name)) {
                    Some(at) => config.teams.remove(at),
                    None => agency_core::config::HostedTeam::new(
                        id("acme"),
                        id(name),
                        id("alice"),
                        agency_core::config::RuntimeCommand::of(vec!["/nonexistent".into()]),
                    ),
                };
                config.teams.insert(index, team.with_delivery(vec![repo]));
            }
        })
        .unwrap();
    {
        let mut state = alice.delivery.0.lock().unwrap();
        state.facts = Some(Ok(facts()));
        state.delay = std::time::Duration::from_millis(1500);
    }
    let began = std::time::Instant::now();
    let (status, answer) = client_evaluation(&alice, "?days=7").await;
    assert_eq!(status, 200, "{answer}");
    let evaluation: Evaluation = serde_json::from_value(answer).unwrap();
    assert_eq!(evaluation.teams.len(), 3, "{:?}", evaluation.unavailable);
    let order: Vec<String> = evaluation
        .teams
        .iter()
        .map(|team| team.team.to_string())
        .collect();
    assert_eq!(
        order,
        ["app", "web", "apple"],
        "in the order of the definition"
    );
    assert!(
        began.elapsed() < std::time::Duration::from_millis(3200),
        "three reads of 1.5 seconds together, not one after the other: {:?}",
        began.elapsed()
    );
}
