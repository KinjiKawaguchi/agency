//! What GitHub adds to a review of progress: the issues closed, the owner's requests, the releases, each repository's
//! merged pull requests by type, and how far each node's release is behind the default branch.
mod common;

use agency_core::about::NODE_VERSION;
use agency_core::delivery::MergedPullRequest;
use agency_core::funding_overview::MAX_RELEASE_CHARS;
use agency_core::peer_about::PeerAbout;
use agency_core::ports::{Behind, OpenRequest, ReleaseCut, RepoFacts};
use agency_proto::about::About;
use agency_proto::org::TeamPlace;
use common::evaluation::{at, configure, facts};
use common::{alice, id, Running};
use reqwest::Client;
use serde_json::Value;

async fn progress(running: &Running) -> Value {
    let response = Client::new()
        .get(format!("{}/api/orgs/acme/progress", running.url()))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status().as_u16(), 200);
    response.json().await.unwrap()
}

/// GitHub's answer for `acme/app` at the node's time (2026-11-24T12:00Z, a week from the 18th).
fn app_facts() -> RepoFacts {
    RepoFacts {
        // Of the issues closed in the week (the one of the 1st is before it, and counted by the search only when
        // it asks for a longer period), three, two of them requests.
        issues_closed: 3,
        requests_closed: 2,
        open_requests: vec![
            OpenRequest {
                number: 31,
                opened_at: at("2026-11-12T08:00:00Z"),
            },
            OpenRequest {
                number: 30,
                opened_at: at("2026-11-10T08:00:00Z"),
            },
        ],
        releases: vec![
            ReleaseCut {
                tag: "v0.7.1".into(),
                published_at: at("2026-11-24T08:00:00Z"),
            },
            ReleaseCut {
                tag: "v0.7.0".into(),
                published_at: at("2026-11-23T08:00:00Z"),
            },
            ReleaseCut {
                tag: "v0.6.0".into(),
                published_at: at("2026-11-01T08:00:00Z"),
            },
        ],
    }
}

/// The pull request of the shared facts, a revert of it, and one merged before the week began.
fn pulls() -> agency_core::delivery::DeliveryFacts {
    let mut found = facts();
    let first: MergedPullRequest = found.pull_requests[0].clone();
    found.pull_requests.push(MergedPullRequest {
        number: 102,
        title: "Revert \"feat(web): add a screen\"".into(),
        merged_at: at("2026-11-24T10:00:00Z"),
        ..first.clone()
    });
    found.pull_requests.push(MergedPullRequest {
        number: 90,
        title: "fix(web): an old one".into(),
        merged_at: at("2026-11-10T10:00:00Z"),
        ..first
    });
    found
}

fn read_github(alice: &Running) {
    let mut state = alice.delivery.0.lock().unwrap();
    state.facts = Some(Ok(pulls()));
    state.repos.insert("acme/app".into(), Ok(app_facts()));
    state.behind.insert(
        format!("v{NODE_VERSION}"),
        Ok(Behind {
            commits: 12,
            feat_commits: Some(4),
        }),
    );
}

#[tokio::test]
async fn the_teams_repository_is_counted_by_default_and_the_numbers_are_the_periods() {
    let (alice, _) = alice().await;
    configure(&alice);
    read_github(&alice);
    let answer = progress(&alice).await;
    let github = &answer["github"];
    assert_eq!(
        github["issuesClosed"], 3,
        "the one of the 1st is before the week"
    );
    assert_eq!(github["ownerRequestsClosed"], 2);
    assert_eq!(github["ownerRequestsOpen"], 2);
    assert_eq!(github["oldestOwnerRequest"]["number"], 30);
    assert_eq!(github["oldestOwnerRequest"]["repo"], "acme/app");
    let tags: Vec<&str> = github["releases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["tag"].as_str().unwrap())
        .collect();
    assert_eq!(
        tags,
        ["v0.7.0", "v0.7.1"],
        "oldest first; v0.6.0 is older than the week"
    );
    let app = &github["byRepository"][0];
    assert_eq!(app["repo"], "acme/app");
    assert_eq!(app["merged"]["feat"], 1);
    assert_eq!(
        app["merged"]["fix"], 0,
        "the one before the week is not counted"
    );
    assert_eq!(app["reverts"], 1);
    assert_eq!(app["issuesClosed"], 3);
    assert_eq!(app["releases"], 2);
    let home = &github["nodes"][0];
    assert_eq!(home["release"], NODE_VERSION);
    assert_eq!(
        (
            home["behindCommits"].as_u64(),
            home["behindFeatCommits"].as_u64()
        ),
        (Some(12), Some(4))
    );
    assert!(github["unavailable"].as_array().unwrap().is_empty());
    assert_eq!(
        alice.delivery.0.lock().unwrap().labels_asked,
        ["owner-request"],
        "the default label"
    );
}

#[tokio::test]
async fn a_repository_that_cannot_be_read_is_named_and_the_others_are_counted() {
    let (alice, _) = alice().await;
    configure(&alice);
    read_github(&alice);
    alice.delivery.0.lock().unwrap().repos.insert(
        "acme/web".into(),
        Ok(RepoFacts {
            open_requests: vec![OpenRequest {
                number: 5,
                opened_at: at("2026-11-05T08:00:00Z"),
            }],
            ..RepoFacts::default()
        }),
    );
    alice
        .node
        .update_config(|config| {
            config.progress = agency_core::config::ProgressConfig::new()
                .with_repos(vec![
                    "acme/app".into(),
                    "acme/web".into(),
                    "acme/gone".into(),
                ])
                .with_owner_request_label("ask");
        })
        .unwrap();
    let answer = progress(&alice).await;
    let github = &answer["github"];
    assert_eq!(github["byRepository"].as_array().unwrap().len(), 2);
    assert_eq!(github["ownerRequestsOpen"], 3, "two of app and one of web");
    assert_eq!(
        (
            github["oldestOwnerRequest"]["repo"].as_str(),
            github["oldestOwnerRequest"]["number"].as_u64()
        ),
        (Some("acme/web"), Some(5)),
        "the oldest of all the repositories read"
    );
    assert_eq!(github["unavailable"][0]["repo"], "acme/gone");
    assert_eq!(
        github["unavailable"][0]["reason"],
        "GitHub did not answer the request"
    );
    assert_eq!(github["issuesClosed"], 3, "what was read is counted");
    assert_eq!(
        alice.delivery.0.lock().unwrap().labels_asked,
        ["ask", "ask", "ask"],
        "the setting's label, for each repository"
    );
    assert!(
        github["nodes"].as_array().unwrap().is_empty(),
        "two repositories and no releaseRepo: no distance is told"
    );
}

#[tokio::test]
async fn the_release_repository_is_named_by_the_setting_and_each_node_is_measured() {
    let (alice, _) = alice().await;
    configure(&alice);
    read_github(&alice);
    alice
        .node
        .update_config(|config| {
            config.progress = agency_core::config::ProgressConfig::new()
                .with_repos(vec!["acme/app".into(), "acme/web".into()])
                .with_release_repo("acme/app");
        })
        .unwrap();
    let origin = "https://lab.example";
    agency_core::orgs::add_team(
        &alice.node,
        &id("acme"),
        TeamPlace::new(id("lab"), "lab", origin),
    )
    .unwrap();
    let mut kept = alice.node.store().peer_abouts(&id("acme")).unwrap();
    let now = alice.node.now_text();
    let own = alice.node.url();
    for (origin, release) in [
        (origin, Some("0.6.0")),
        ("https://far.example", None),
        (own.as_str(), Some("0.1.0")),
    ] {
        kept.insert(
            origin.to_owned(),
            PeerAbout {
                about: release.map(About::of_release),
                read_at: Some(now.clone()),
                tried_at: now.clone(),
                ..PeerAbout::default()
            },
        );
    }
    alice
        .node
        .store()
        .save_peer_abouts(&id("acme"), &kept)
        .unwrap();
    alice.delivery.0.lock().unwrap().behind.insert(
        "v0.6.0".into(),
        Ok(Behind {
            commits: 300,
            feat_commits: None,
        }),
    );
    let answer = progress(&alice).await;
    let nodes = answer["github"]["nodes"].as_array().unwrap();
    let by_origin = |wanted: &str| {
        nodes
            .iter()
            .find(|one| one["origin"] == wanted)
            .unwrap()
            .clone()
    };
    assert_eq!(nodes[0]["release"], NODE_VERSION, "this node first");
    assert_eq!(
        nodes.len(),
        3,
        "this node is not listed twice, whatever it kept of itself"
    );
    let lab = by_origin(origin);
    assert_eq!(lab["release"], "0.6.0");
    assert_eq!(lab["behindCommits"], 300);
    assert!(
        lab.get("behindFeatCommits").is_none(),
        "GitHub did not list them all"
    );
    let far = by_origin("https://far.example");
    assert!(
        far.get("release").is_none() && far["reason"].is_string(),
        "{far}"
    );
    assert!(far.get("behindCommits").is_none());
}

#[tokio::test]
async fn the_release_another_node_names_is_shown_as_printable_text_and_cut() {
    let (alice, _) = alice().await;
    configure(&alice);
    read_github(&alice);
    alice
        .node
        .update_config(|config| {
            config.progress = agency_core::config::ProgressConfig::new()
                .with_repos(vec!["acme/app".into()])
                .with_release_repo("acme/app");
        })
        .unwrap();
    let origin = "https://lab.example";
    agency_core::orgs::add_team(
        &alice.node,
        &id("acme"),
        TeamPlace::new(id("lab"), "lab", origin),
    )
    .unwrap();
    let said = format!("0.6.0\u{202e}{}", "9".repeat(60));
    let mut kept = alice.node.store().peer_abouts(&id("acme")).unwrap();
    let now = alice.node.now_text();
    kept.insert(
        origin.to_owned(),
        PeerAbout {
            about: Some(About::of_release(said.clone())),
            read_at: Some(now.clone()),
            tried_at: now,
            ..PeerAbout::default()
        },
    );
    alice
        .node
        .store()
        .save_peer_abouts(&id("acme"), &kept)
        .unwrap();
    let answer = progress(&alice).await;
    let lab = answer["github"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["origin"] == origin)
        .unwrap()
        .clone();
    let release = lab["release"].as_str().unwrap();
    assert!(release.starts_with("0.6.0?"), "{release}");
    assert!(!release.contains('\u{202e}'));
    assert_eq!(release.chars().count(), MAX_RELEASE_CHARS);
    assert!(
        !answer.to_string().contains('\u{202e}'),
        "nowhere in the JSON"
    );
}

#[tokio::test]
async fn a_release_whose_tag_cannot_be_compared_says_why_and_a_node_without_delivery_has_no_github()
{
    let (alice, _) = alice().await;
    configure(&alice);
    {
        let mut state = alice.delivery.0.lock().unwrap();
        state.facts = Some(Ok(facts()));
        state.repos.insert("acme/app".into(), Ok(app_facts()));
        state.behind.insert(
            format!("v{NODE_VERSION}"),
            Err("GitHub did not answer in time".into()),
        );
    }
    let answer = progress(&alice).await;
    let home = &answer["github"]["nodes"][0];
    assert_eq!(home["reason"], "GitHub did not answer in time");
    assert!(home.get("behindCommits").is_none());

    let (bare, _) = common::alice().await;
    let answer = progress(&bare).await;
    assert!(
        answer.get("github").is_none(),
        "no repository to read: left out, never empty"
    );
}

#[tokio::test]
async fn what_github_said_is_given_again_for_ten_minutes_and_read_again_when_it_matters() {
    use agency_proto::clock::Duration;
    let (alice, _) = alice().await;
    configure(&alice);
    read_github(&alice);
    let asked = |alice: &Running| alice.delivery.0.lock().unwrap().labels_asked.len();
    progress(&alice).await;
    assert_eq!(asked(&alice), 1);
    progress(&alice).await;
    assert_eq!(
        asked(&alice),
        1,
        "a second review within the window makes no new call to GitHub"
    );

    alice.clock.advance(Duration::minutes(9));
    progress(&alice).await;
    assert_eq!(
        asked(&alice),
        1,
        "9 minutes on, it is still the same answer"
    );

    let wider = Client::new()
        .get(format!("{}/api/orgs/acme/progress?days=30", alice.url()))
        .send()
        .await
        .unwrap();
    assert_eq!(wider.status().as_u16(), 200);
    assert_eq!(asked(&alice), 2, "other days are another question");

    alice
        .node
        .update_config(|config| {
            config.progress =
                agency_core::config::ProgressConfig::new().with_owner_request_label("ask");
        })
        .unwrap();
    progress(&alice).await;
    assert_eq!(
        asked(&alice),
        3,
        "a change of the configuration is read again"
    );
    assert_eq!(
        alice
            .delivery
            .0
            .lock()
            .unwrap()
            .labels_asked
            .last()
            .unwrap(),
        "ask"
    );

    alice.clock.advance(Duration::minutes(11));
    progress(&alice).await;
    assert_eq!(asked(&alice), 4, "past ten minutes, it is read again");
}

#[tokio::test]
async fn what_is_still_being_read_is_named_and_the_answer_is_not_given_again_as_it_was() {
    use agency_core::ports::STILL_BEING_READ;
    let (alice, _) = alice().await;
    configure(&alice);
    read_github(&alice);
    // The agency repository's read has not finished when the review asks, and the release's distance neither.
    {
        let mut state = alice.delivery.0.lock().unwrap();
        state
            .repos
            .insert("acme/app".into(), Err(STILL_BEING_READ.into()));
        state
            .behind
            .insert(format!("v{NODE_VERSION}"), Err(STILL_BEING_READ.into()));
    }
    let answer = progress(&alice).await;
    let github = &answer["github"];
    assert_eq!(github["unavailable"][0]["repo"], "acme/app");
    assert_eq!(github["unavailable"][0]["reason"], STILL_BEING_READ);
    assert!(github["byRepository"].as_array().unwrap().is_empty());

    // The read finishes. Within the ten minutes the answer was kept, the next review has it: an answer that named what
    // was still being read is not the one given again.
    alice
        .delivery
        .0
        .lock()
        .unwrap()
        .repos
        .insert("acme/app".into(), Ok(app_facts()));
    let later = progress(&alice).await;
    assert!(
        later["github"]["unavailable"]
            .as_array()
            .unwrap()
            .is_empty(),
        "{later}"
    );
    assert_eq!(later["github"]["issuesClosed"], 3);
    assert_eq!(later["github"]["byRepository"][0]["repo"], "acme/app");
}

#[tokio::test]
async fn a_slow_github_does_not_hold_the_review_and_what_it_was_reading_is_there_next_time() {
    use agency_core::ports::STILL_BEING_READ;
    let (runtime, memory) = common::memory_runtime();
    let alice = common::alice_on(
        common::node_reading_through_the_cache("alice", runtime).await,
        &memory,
    );
    configure(&alice);
    read_github(&alice);
    // The issues, the requests and the releases of the repository, and the distance of the release, take longer than
    // the 8 seconds the review waits for what is not kept yet.
    alice.delivery.0.lock().unwrap().repo_delay = std::time::Duration::from_secs(12);

    let began = std::time::Instant::now();
    let early = progress(&alice).await;
    assert!(
        began.elapsed() < std::time::Duration::from_secs(11),
        "the review did not wait for every read of GitHub: {:?}",
        began.elapsed()
    );
    let github = &early["github"];
    assert_eq!(github["unavailable"][0]["repo"], "acme/app", "{early}");
    assert_eq!(github["unavailable"][0]["reason"], STILL_BEING_READ);
    assert_eq!(
        github["nodes"][0]["reason"], STILL_BEING_READ,
        "the node's distance is named too"
    );

    // The reads went on: the next review has them at once.
    tokio::time::sleep(std::time::Duration::from_secs(5)).await;
    let again = std::time::Instant::now();
    let later = progress(&alice).await;
    assert!(
        again.elapsed() < std::time::Duration::from_secs(3),
        "{:?}",
        again.elapsed()
    );
    let github = &later["github"];
    assert!(
        github["unavailable"].as_array().unwrap().is_empty(),
        "{later}"
    );
    assert_eq!(github["issuesClosed"], 3);
    assert_eq!(github["nodes"][0]["behindCommits"], 12);
}

/// What this node kept of the org's other nodes cannot be read: the nodes are not measured, and the release repository
/// is named as unavailable with the reason, instead of a list of nodes that leaves the others out.
#[tokio::test]
async fn the_nodes_are_not_measured_while_what_was_kept_of_them_cannot_be_read() {
    let (alice, _) = alice().await;
    configure(&alice);
    read_github(&alice);
    let abouts = alice.data_dir().join("about").join("acme.json");
    std::fs::create_dir_all(abouts.parent().unwrap()).unwrap();
    std::fs::write(&abouts, "{ not an about").unwrap();
    let answer = progress(&alice).await;
    let github = &answer["github"];
    assert!(github["nodes"].as_array().unwrap().is_empty(), "{github}");
    let unavailable = github["unavailable"].as_array().unwrap();
    assert!(
        unavailable.iter().any(|one| one["reason"]
            .as_str()
            .unwrap_or_default()
            .contains("about/acme.json")),
        "{github}"
    );
}
