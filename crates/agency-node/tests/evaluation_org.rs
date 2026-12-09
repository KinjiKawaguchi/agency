//! The evaluation of every team of an org, over the Client API: the teams of this node are worked out here and
//! the others are read from the nodes they run on, over the federation route (`evaluation.rs` is the team's own).
mod common;

use agency_proto::clock;
use agency_proto::evaluation::Evaluation;
use common::evaluation::{client_evaluation, configure, facts, federated, path};
use common::{alice, id, joined_bob, memory_runtime, node_with, Running};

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
    assert_eq!(answer["unavailable"][0]["code"], "couldNotReach");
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
    let copy = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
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
    assert_eq!(answer["unavailable"][0]["code"], "badAnswer");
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
        (
            vec!["acme/app", "../app"],
            "teams[0].delivery.repos[1] is not written owner/name",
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
    assert_eq!(
        early.unavailable[0].code, None,
        "a read still going on is this node's own, not another node's"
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
